// The look on the page (ADR-0020): its layout rules (src/lib/look.ts) and the custom properties a
// resolved look sets (src/lib/state/look.svelte.ts), with jf-web's resolution.

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import * as jf from '../../generated/wasm/jf_web.js';
import type { MiniPlayerSettings, WebSettings } from '../../src/lib/core/types';
import type { Jf } from '../../src/lib/core/wasm';
import { arrangement, bottomPlayer, COMPACT, compactGrid, homeSections, placesInOrder } from '../../src/lib/look';
import { Look, lookCss, type LookValue, scaledTokens } from '../../src/lib/state/look.svelte';
import { Settings } from '../../src/lib/state/settings.svelte';

// The build reads the tokens with Vite's ?raw; the tests read the same file.
const TOKENS = scaledTokens(readFileSync(fileURLToPath(new URL('../../generated/tokens.css', import.meta.url)), 'utf8'));

beforeAll(() => {
  const wasm = fileURLToPath(new URL('../../generated/wasm/jf_web_bg.wasm', import.meta.url));
  jf.initSync({ module: readFileSync(wasm) });
});

describe('look layout', () => {
  it('picks the bottom player for the mini-player style', () => {
    expect(bottomPlayer('Bar', true)).toBe('bar');
    expect(bottomPlayer('Bar', false)).toBe('mini');
    expect(bottomPlayer('Compact', true)).toBe('mini');
    expect(bottomPlayer('Floating', true)).toBe('floating');
  });

  it('arranges Now Playing for the layout and the pane', () => {
    expect(arrangement('Stage', 'lyrics')).toBe('stage');
    expect(arrangement('Artwork', 'lyrics')).toBe('cover');
    expect(arrangement('Artwork', 'queue')).toBe('stage');
    expect(arrangement('Lyrics', 'info')).toBe('wide-pane');
  });

  it('orders the places the page has, once each', () => {
    const have = new Map<string, string>([
      ['Home', 'home'],
      ['Albums', 'library'],
      ['Songs', 'library'],
      ['Search', 'search'],
    ]);
    expect(placesInOrder(['Songs', 'Playlists', 'Home', 'Albums', 'Search'], have as never)).toEqual(['library', 'home', 'search']);
    expect(homeSections(['MostPlayed', 'RecentlyAdded', 'Summary'])).toEqual(['MostPlayed', 'RecentlyAdded', 'Summary']);
    expect(homeSections(['Favourites', 'Summary', 'Favourites'])).toEqual(['Favourites', 'Summary']);
    expect(placesInOrder(['Downloads', 'Playlists', 'Favourites'], new Map([['Playlists', 'p'], ['Favourites', 'f']]) as never)).toEqual(['p', 'f']);
  });
});

describe('Home’s Compact layout (ADR-0050)', () => {
  it('has as many columns as fit, each at least 260 px wide', () => {
    expect(COMPACT).toEqual({ column: 260, gap: 12, rows: 4 });
    expect(compactGrid(343, 40).columns).toBe(1);
    expect(compactGrid(531, 40).columns).toBe(1);
    expect(compactGrid(532, 40).columns).toBe(2);
    expect(compactGrid(1112, 40)).toEqual({ columns: 4, rows: 4, shown: 16 });
    // Before the page is measured there is one column.
    expect(compactGrid(0, 40)).toEqual({ columns: 1, rows: 4, shown: 4 });
  });

  it('is at most four rows high, and a few entries stand side by side', () => {
    expect(compactGrid(1112, 3)).toEqual({ columns: 4, rows: 1, shown: 3 });
    expect(compactGrid(1112, 9)).toEqual({ columns: 4, rows: 3, shown: 9 });
    expect(compactGrid(343, 3)).toEqual({ columns: 1, rows: 3, shown: 3 });
    expect(compactGrid(343, 9)).toEqual({ columns: 1, rows: 4, shown: 4 });
    expect(compactGrid(343, 0)).toEqual({ columns: 1, rows: 0, shown: 0 });
  });
});

describe('look on the page', () => {
  const resolve = (look?: object, vinyl = false, pro = true): LookValue =>
    JSON.parse(
      jf.resolve_look(look ? JSON.stringify(look) : undefined, look ? 'org.jellyfesh.customize' : undefined, JSON.stringify({ vinyl, pro })),
    );

  it('changes nothing the tokens set with the defaults', () => {
    const defaults = resolve();
    expect(defaults.customized).toBe(false);
    expect(defaults.density_scale).toBe(1);
    const css = lookCss(defaults, TOKENS);
    expect(css).not.toMatch(/--jf-radius-r-lg/);
    expect(css).not.toMatch(/--jf-space-s4/);
    expect(css).not.toContain('glow');
    expect(css).toContain('--jf-lyrics-highlight:var(--jf-ink-90);');
    expect(css).toContain('--jf-text-scale:1;');
  });

  it('scales radii, spacing, blur and type, and sets the face, weight and highlight', () => {
    const look = resolve({
      corner_scale: 2,
      glass: 0.5,
      text_scale: 1.2,
      density: 'Roomy',
      typeface: 'Serif',
      lyrics_weight: 'Heavy',
      // A plugin made before v0.1.1 may still send a glow: it is ignored (ADR-0038).
      lyrics_glow: 1,
      lyrics_highlight: { Custom: 0xff8800 },
    });
    expect(look.customized).toBe(true);
    expect(look.density_scale).toBeCloseTo(1.2, 5);
    expect(TOKENS.radii.length).toBeGreaterThan(5);
    const css = lookCss(look, TOKENS);
    expect(css).toContain('--jf-radius-r-lg:24.00px;');
    // Capsules and circles stay round (the Mac's Capsule and Circle): r-full is never scaled.
    expect(css).not.toContain('--jf-radius-r-full');
    expect(lookCss(resolve({ corner_scale: 0 }), TOKENS)).not.toContain('--jf-radius-r-full');
    expect(css).toContain('--jf-space-s4:19.20px;');
    expect(css).toContain('--jf-glass-blur:13.00px;');
    expect(css).toContain('--jf-text-scale:1.2');
    expect(css).toMatch(/--jf-font-sans:ui-serif/);
    expect(css).toContain('--jf-lyrics-line-weight:800;');
    expect(css).not.toContain('glow');
    expect('lyrics_glow' in look).toBe(false);
    expect(css).toContain('--jf-lyrics-highlight:#ff8800;');
  });

  it('shows the vinyl record while the setting is on and Pro is active, with or without a plugin', () => {
    expect(resolve(undefined, true, true).vinyl).toBe(true);
    expect(resolve(undefined, true, true).customized).toBe(false);
    expect(resolve(undefined, true, false).vinyl).toBe(false);
    expect(resolve({ corner_scale: 2 }, true, true).vinyl).toBe(true);
    expect(resolve({ corner_scale: 2 }, false, true).vinyl).toBe(false);
  });
});

describe('the mini player’s window in the look (ADR-0049)', () => {
  /** The page's look with no plugin and Pro off, and how often it was resolved. */
  function setUp() {
    const settings = new Settings(new jf.Core(1, 2), jf.LookTrial);
    const quiet = { onChange: () => () => {} };
    const look = new Look(jf as unknown as Jf, { ...quiet, plugins: [] } as never, { ...quiet, active: false, sheet: false } as never, settings);
    let resolved = -1;
    look.onChange(() => (resolved += 1));
    const change = (part: Partial<MiniPlayerSettings>) => settings.update((draft: WebSettings) => Object.assign(draft.mini_player, part));
    return { look, settings, change, resolved: () => resolved };
  }

  it('is a card of 340 × 122 at first', () => {
    expect(setUp().look.value.mini_window).toMatchObject({ layout: 'card', width: 340, height: 122, lyrics_line: true });
  });

  it('follows its layout when nothing else changes', () => {
    const { look, change, resolved } = setUp();
    change({ layout: 'bar' });
    expect(look.value.mini_window).toMatchObject({ layout: 'bar', width: 400, height: 52 });
    expect(resolved()).toBe(1);
    change({ layout: 'cover' });
    expect(look.value.mini_window).toMatchObject({ layout: 'cover', width: 224, height: 224 });
    expect(resolved()).toBe(2);
  });

  it('follows each of its other settings alone, too', () => {
    const { look, change, resolved } = setUp();
    change({ size: 'large' });
    expect(look.value.mini_window).toMatchObject({ width: 424, height: 152 });
    change({ size: 'custom', width: 300, height: 110 });
    expect(look.value.mini_window).toMatchObject({ width: 300, height: 110 });
    change({ width: 500 });
    expect(look.value.mini_window).toMatchObject({ width: 500, height: 110 });
    change({ height: 150 });
    expect(look.value.mini_window).toMatchObject({ width: 500, height: 150 });
    change({ show_lyrics_line: false });
    expect(look.value.mini_window.lyrics_line).toBe(false);
    change({ shape: 'square' });
    expect(look.value.mini_window).toMatchObject({ shape: 'square', corner: 0 });
    expect(resolved()).toBe(6);
  });

  it('is left alone by settings that are not the look’s', () => {
    const { look, settings, resolved } = setUp();
    const window = look.value.mini_window;
    settings.update((draft) => (draft.lyrics_size = 'large'));
    settings.update((draft) => (draft.navigation = 'rail'));
    expect(resolved()).toBe(0);
    expect(look.value.mini_window).toBe(window);
  });
});
