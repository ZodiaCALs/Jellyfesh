// Two Misty 1.2 choices in Settings › Appearance (docs/ui.md, v0.0.10): the Panel Material menus
// and popovers open on, and the Now Playing backdrop (Artwork, Blurred Cover, Misty). Both are the
// web's settings (jf-web's WebSettings, as the core's Settings have them); this module marks the
// page for the Panel Material and moves the choices this browser kept before they were settings
// into them, once. The rules are plain functions, which the unit tests check.

import type { WebSettings } from '../core/types';
import { forget, remembered } from './prefs';
import type { Settings } from './settings.svelte';

/** Solid Cloud (the default), or a frosted fill over Veil's blur. */
export type PanelMaterial = WebSettings['panel_material'];

/** The Now Playing backdrops, in the order Settings lists them. */
export const BACKDROPS = ['artwork', 'blurred_cover', 'misty'] as const satisfies readonly WebSettings['style'][];
export type Backdrop = WebSettings['style'];

/**
 * The material menus open on: the chosen one, unless glass is solid anyway (Reduce Motion and
 * Transparency, or the system's reduce-transparency setting), when it is Solid.
 */
export function materialInUse(choice: PanelMaterial, solidOnly: boolean): PanelMaterial {
  return solidOnly ? 'solid' : choice;
}

/**
 * What the choices this browser kept before they were settings change (v0.0.10's first web
 * builds kept Blurred Cover over the Artwork style, and the Panel Material): nothing when they
 * were the defaults, or the settings already say otherwise.
 */
export function keptChoices(
  kept: { blurredCover: unknown; panelMaterial: unknown },
  settings: Pick<WebSettings, 'style' | 'panel_material'>,
): Partial<Pick<WebSettings, 'style' | 'panel_material'>> | null {
  const change: Partial<Pick<WebSettings, 'style' | 'panel_material'>> = {};
  if (kept.blurredCover === true && settings.style === 'artwork') change.style = 'blurred_cover';
  if (kept.panelMaterial === 'frosted' && settings.panel_material === 'solid') change.panel_material = 'frosted';
  return Object.keys(change).length > 0 ? change : null;
}

export class Surfaces {
  /** The system asks for less transparency (prefers-reduced-transparency). */
  private systemSolid = $state(false);

  constructor(private readonly settings: Settings) {
    const change = keptChoices(
      { blurredCover: remembered<unknown>('blurred-cover', false), panelMaterial: remembered<unknown>('panel-material', 'solid') },
      settings.value,
    );
    if (change) settings.update((draft) => Object.assign(draft, change));
    forget('blurred-cover');
    forget('panel-material');
    const query = typeof matchMedia === 'function' ? matchMedia('(prefers-reduced-transparency: reduce)') : null;
    if (query) {
      this.systemSolid = query.matches;
      query.addEventListener('change', () => {
        this.systemSolid = query.matches;
        this.apply();
      });
    }
    settings.onChange(() => this.apply());
    this.apply();
  }

  /** The Panel Material chosen in Settings › Appearance › Transparency. */
  get panelMaterial(): PanelMaterial {
    return this.settings.value.panel_material;
  }

  /** Frosted can't be used now: menus are solid whatever is chosen. */
  get solidOnly(): boolean {
    return this.settings.value.reduce_effects || this.systemSolid;
  }

  /** The Now Playing backdrop in use. */
  get backdrop(): Backdrop {
    return this.settings.value.style;
  }

  setPanelMaterial(material: PanelMaterial) {
    this.settings.update((draft) => (draft.panel_material = material));
  }

  chooseBackdrop(backdrop: Backdrop) {
    this.settings.update((draft) => (draft.style = backdrop));
  }

  /** Marks the page for app.css: data-panel-material="frosted" only while menus are frosted. */
  private apply() {
    if (typeof document === 'undefined') return;
    document.documentElement.dataset.panelMaterial = materialInUse(this.settings.value.panel_material, this.solidOnly);
  }
}
