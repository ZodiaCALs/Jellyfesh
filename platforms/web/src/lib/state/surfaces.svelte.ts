// Two Misty 1.2 choices the core's settings don't hold yet (docs/ui.md, v0.0.10): the Panel
// Material menus and popovers open on, and the Blurred Cover backdrop of Now Playing. The spec
// marks both as waiting for the core; until then this browser keeps them beside the core's
// settings, as per-browser conveniences (prefs.ts). Blurred Cover sits on top of the core's
// Artwork style, so the core's settings stay valid as they are. The rules are plain functions,
// which the unit tests check.

import type { WebSettings } from '../core/types';
import { remember, remembered } from './prefs';
import type { Settings } from './settings.svelte';

/** Solid Cloud (the default), or a 90 % Cloud fill over Veil's blur. */
export type PanelMaterial = 'solid' | 'frosted';

/** The Now Playing backdrops, in the order Settings lists them. */
export const BACKDROPS = ['artwork', 'blurred-cover', 'misty'] as const;
export type Backdrop = (typeof BACKDROPS)[number];

/** A kept Panel Material: anything but Frosted reads as the default, Solid. */
export function panelMaterialOf(value: unknown): PanelMaterial {
  return value === 'frosted' ? 'frosted' : 'solid';
}

/**
 * The material menus open on: the chosen one, unless glass is solid anyway (Reduce Motion and
 * Transparency, or the system's reduce-transparency setting), when it is Solid.
 */
export function materialInUse(choice: PanelMaterial, solidOnly: boolean): PanelMaterial {
  return solidOnly ? 'solid' : choice;
}

/** The backdrop shown: the core's style, with this browser's Blurred Cover over Artwork. */
export function backdropOf(style: WebSettings['style'], blurredCover: boolean): Backdrop {
  if (style === 'misty') return 'misty';
  return blurredCover ? 'blurred-cover' : 'artwork';
}

/** What choosing a backdrop sets: the core's style, and whether this browser blurs the cover. */
export function backdropChoice(backdrop: Backdrop): { style: WebSettings['style']; blurredCover: boolean } {
  switch (backdrop) {
    case 'misty':
      return { style: 'misty', blurredCover: false };
    case 'blurred-cover':
      return { style: 'artwork', blurredCover: true };
    default:
      return { style: 'artwork', blurredCover: false };
  }
}

export class Surfaces {
  /** The Panel Material chosen in Settings › Appearance › Transparency. */
  panelMaterial = $state<PanelMaterial>('solid');
  private blurredCover = $state(false);
  /** The system asks for less transparency (prefers-reduced-transparency). */
  private systemSolid = $state(false);

  constructor(private readonly settings: Settings) {
    this.panelMaterial = panelMaterialOf(remembered<unknown>('panel-material', 'solid'));
    this.blurredCover = remembered<unknown>('blurred-cover', false) === true;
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

  /** Frosted can't be used now: menus are solid whatever is chosen. */
  get solidOnly(): boolean {
    return this.settings.value.reduce_effects || this.systemSolid;
  }

  /** The Now Playing backdrop in use. */
  get backdrop(): Backdrop {
    return backdropOf(this.settings.value.style, this.blurredCover);
  }

  setPanelMaterial(material: PanelMaterial) {
    this.panelMaterial = material;
    remember('panel-material', material);
    this.apply();
  }

  chooseBackdrop(backdrop: Backdrop) {
    const { style, blurredCover } = backdropChoice(backdrop);
    this.blurredCover = blurredCover;
    remember('blurred-cover', blurredCover);
    if (this.settings.value.style !== style) this.settings.update((draft) => (draft.style = style));
  }

  /** Marks the page for app.css: data-panel-material="frosted" only while menus are frosted. */
  private apply() {
    if (typeof document === 'undefined') return;
    document.documentElement.dataset.panelMaterial = materialInUse(this.panelMaterial, this.solidOnly);
  }
}
