// The v0.0.10 state rules behind Misty 1.2 in the web (docs/ui.md, "Rows, glass and Misty 1.2"):
// the Panel Material menus and popovers open on and the Now Playing backdrop (both settings, with
// what this browser kept before moving into them once), and which card a page closing focuses
// again (PRI-06).

import { describe, expect, it } from 'vitest';
import type { Item, WebSettings } from '../../src/lib/core/types';
import type { Settings } from '../../src/lib/state/settings.svelte';
import { itemKey, returnKey } from '../../src/lib/state/nav.svelte';
import { BACKDROPS, keptChoices, materialInUse, Surfaces } from '../../src/lib/state/surfaces.svelte';

function settingsOf(value: Partial<WebSettings>): { settings: Settings; updates: () => number } {
  const current = { style: 'artwork', panel_material: 'solid', reduce_effects: false, ...value } as WebSettings;
  let count = 0;
  const settings = {
    value: current,
    update(change: (draft: WebSettings) => void) {
      count += 1;
      change(current);
    },
    // Looks are tried (ADR-0046); this stand-in shows them at once.
    tryLooks(change: (draft: WebSettings) => void) {
      count += 1;
      change(current);
    },
    onChange: () => () => {},
  } as unknown as Settings;
  return { settings, updates: () => count };
}

describe('the Panel Material (MAT-05)', () => {
  it('stays Solid while glass is solid anyway, whatever is chosen', () => {
    expect(materialInUse('frosted', false)).toBe('frosted');
    expect(materialInUse('frosted', true)).toBe('solid');
    expect(materialInUse('solid', false)).toBe('solid');
    expect(materialInUse('solid', true)).toBe('solid');
  });

  it('is a setting, and Reduce Motion and Transparency keeps menus solid', () => {
    const { settings } = settingsOf({ reduce_effects: true });
    const surfaces = new Surfaces(settings);
    surfaces.setPanelMaterial('frosted');
    expect(settings.value.panel_material).toBe('frosted');
    expect(surfaces.panelMaterial).toBe('frosted');
    expect(surfaces.solidOnly).toBe(true);
    settings.value.reduce_effects = false;
    expect(surfaces.solidOnly).toBe(false);
  });
});

describe('the Now Playing backdrop', () => {
  it('lists Artwork, Blurred Cover, Misty and Fluid, in that order, as the settings name them', () => {
    expect([...BACKDROPS]).toEqual(['artwork', 'blurred_cover', 'misty', 'fluid']);
    const { settings } = settingsOf({});
    const surfaces = new Surfaces(settings);
    surfaces.chooseBackdrop('blurred_cover');
    expect(settings.value.style).toBe('blurred_cover');
    expect(surfaces.backdrop).toBe('blurred_cover');
  });
});

describe('choices this browser kept before they were settings', () => {
  it('move into the settings once, when they are not the defaults', () => {
    expect(keptChoices({ blurredCover: true, panelMaterial: 'frosted' }, { style: 'artwork', panel_material: 'solid' })).toEqual({
      style: 'blurred_cover',
      panel_material: 'frosted',
    });
    expect(keptChoices({ blurredCover: false, panelMaterial: 'solid' }, { style: 'artwork', panel_material: 'solid' })).toBeNull();
    // The settings already say otherwise (Misty chosen since): they win.
    expect(keptChoices({ blurredCover: true, panelMaterial: 'odd' }, { style: 'misty', panel_material: 'solid' })).toBeNull();
  });

  it('leave the settings alone when nothing was kept', () => {
    const { settings, updates } = settingsOf({});
    void new Surfaces(settings);
    expect(updates()).toBe(0);
  });
});

describe('back to a gallery (PRI-06)', () => {
  const album = { id: 'al1', kind: 'Album', title: 'Invented Album' } as Item;

  it('knows a page by the card that opens it', () => {
    expect(returnKey({ view: 'browse', plugin: 'org.example.music', item: album })).toBe(itemKey('org.example.music', 'al1'));
    // A Jellyfesh playlist's card is the playlist as an item (src/lib/playlists.ts).
    expect(returnKey({ view: 'playlist', id: 5 })).toBe(itemKey('jellyfesh', 'jellyfesh-playlist:5'));
  });

  it('has nothing to focus for pages no card opens', () => {
    expect(returnKey({ view: 'source', plugin: 'org.example.music' })).toBeNull();
    expect(returnKey({ view: 'root', plugin: 'org.example.music' })).toBeNull();
    expect(returnKey({ view: 'albums' })).toBeNull();
  });

  it('keeps sources apart', () => {
    expect(itemKey('a', 'b:c')).not.toBe(itemKey('a:b', 'c'));
  });
});
