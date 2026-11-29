// The v0.0.10 state rules behind Misty 1.2 in the web (docs/ui.md, "Rows, glass and Misty 1.2"):
// the Panel Material menus and popovers open on, the Blurred Cover backdrop kept beside the core's
// settings until the core has it, and which card a page closing focuses again (PRI-06).

import { describe, expect, it } from 'vitest';
import type { Item, WebSettings } from '../../src/lib/core/types';
import type { Settings } from '../../src/lib/state/settings.svelte';
import { itemKey, returnKey } from '../../src/lib/state/nav.svelte';
import {
  BACKDROPS,
  backdropChoice,
  backdropOf,
  materialInUse,
  panelMaterialOf,
  Surfaces,
} from '../../src/lib/state/surfaces.svelte';

describe('the Panel Material (MAT-05)', () => {
  it('reads anything kept but Frosted as Solid, the default', () => {
    expect(panelMaterialOf('frosted')).toBe('frosted');
    expect(panelMaterialOf('solid')).toBe('solid');
    for (const kept of [undefined, null, '', 'clear', 1, true, { material: 'frosted' }]) expect(panelMaterialOf(kept)).toBe('solid');
  });

  it('stays Solid while glass is solid anyway, whatever is chosen', () => {
    expect(materialInUse('frosted', false)).toBe('frosted');
    expect(materialInUse('frosted', true)).toBe('solid');
    expect(materialInUse('solid', false)).toBe('solid');
    expect(materialInUse('solid', true)).toBe('solid');
  });
});

describe('the Now Playing backdrop', () => {
  it('lists Artwork, Blurred Cover and Misty, in that order', () => {
    expect([...BACKDROPS]).toEqual(['artwork', 'blurred-cover', 'misty']);
  });

  it('shows Blurred Cover only over the core’s Artwork style', () => {
    expect(backdropOf('artwork', false)).toBe('artwork');
    expect(backdropOf('artwork', true)).toBe('blurred-cover');
    expect(backdropOf('misty', false)).toBe('misty');
    // Misty chosen in another app (or before this browser's choice) wins over a kept Blurred Cover.
    expect(backdropOf('misty', true)).toBe('misty');
  });

  it('sets what each choice needs, and reads it back as the same choice', () => {
    expect(backdropChoice('artwork')).toEqual({ style: 'artwork', blurredCover: false });
    expect(backdropChoice('blurred-cover')).toEqual({ style: 'artwork', blurredCover: true });
    expect(backdropChoice('misty')).toEqual({ style: 'misty', blurredCover: false });
    for (const backdrop of BACKDROPS) {
      const { style, blurredCover } = backdropChoice(backdrop);
      expect(backdropOf(style, blurredCover)).toBe(backdrop);
    }
  });

  it('changes the core’s settings only when the style changes', () => {
    const value = { style: 'artwork', reduce_effects: false } as WebSettings;
    let updates = 0;
    const settings = {
      value,
      update(change: (draft: WebSettings) => void) {
        updates += 1;
        change(value);
      },
      onChange: () => () => {},
    } as unknown as Settings;
    const surfaces = new Surfaces(settings);
    expect(surfaces.backdrop).toBe('artwork');
    surfaces.chooseBackdrop('blurred-cover');
    expect(surfaces.backdrop).toBe('blurred-cover');
    expect(updates).toBe(0);
    surfaces.chooseBackdrop('misty');
    expect(value.style).toBe('misty');
    expect(surfaces.backdrop).toBe('misty');
    surfaces.chooseBackdrop('artwork');
    expect(value.style).toBe('artwork');
    expect(surfaces.backdrop).toBe('artwork');
    expect(updates).toBe(2);
  });

  it('keeps menus solid under Reduce Motion and Transparency', () => {
    const value = { style: 'artwork', reduce_effects: true } as WebSettings;
    const settings = { value, update: () => {}, onChange: () => () => {} } as unknown as Settings;
    const surfaces = new Surfaces(settings);
    surfaces.setPanelMaterial('frosted');
    expect(surfaces.panelMaterial).toBe('frosted');
    expect(surfaces.solidOnly).toBe(true);
    value.reduce_effects = false;
    expect(surfaces.solidOnly).toBe(false);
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
