// Choices in Settings › Appearance about surfaces (docs/ui.md): the Panel Material menus and
// popovers open on and the Now Playing backdrop (Artwork, Blurred Cover, Misty; Misty 1.2,
// v0.0.10), and from v0.1.1 the glass style and the Fluid backdrop with its motion (ADR-0039,
// Jellyfesh Pro: without Pro, choosing them opens the Pro sheet and changes nothing). All are the
// web's settings (jf-web's WebSettings, as the core's Settings have them); this module marks the
// page for the Panel Material and moves the choices this browser kept before they were settings
// into them, once. The rules are plain functions, which the unit tests check.

import type { FluidMotion, GlassStyle, WebSettings } from '../core/types';
import { forget, remembered } from './prefs';
import type { Settings } from './settings.svelte';

/** Solid Cloud (the default), or a frosted fill over Veil's blur. */
export type PanelMaterial = WebSettings['panel_material'];

/** The Now Playing backdrops, in the order Settings lists them. */
export const BACKDROPS = ['artwork', 'blurred_cover', 'misty', 'fluid'] as const satisfies readonly WebSettings['style'][];
export type Backdrop = WebSettings['style'];

/** The glass styles, in the order Settings lists them (ADR-0039). */
export const GLASS_STYLES = ['standard', 'clear', 'frosted', 'smoked', 'milky', 'deep'] as const satisfies readonly GlassStyle[];

/** The Fluid backdrop's motions, slowest first. */
export const FLUID_MOTIONS = ['calm', 'flowing', 'lively'] as const satisfies readonly FluidMotion[];

/** Whether a choice needs Jellyfesh Pro: the Fluid backdrop and every glass style but Standard. */
export function needsPro(choice: { backdrop?: Backdrop; glassStyle?: GlassStyle }): boolean {
  return choice.backdrop === 'fluid' || (choice.glassStyle !== undefined && choice.glassStyle !== 'standard');
}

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

/** What the surfaces need of Jellyfesh Pro: whether it is on, and its sheet. */
export interface ProGate {
  readonly active: boolean;
  sheet: boolean;
}

export class Surfaces {
  /** The system asks for less transparency (prefers-reduced-transparency). */
  private systemSolid = $state(false);
  /** Jellyfesh Pro, once the page has it (the glass styles and Fluid ask for it). */
  pro: ProGate | null = null;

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

  /** The glass style chosen in Settings › Appearance › Transparency. */
  get glassStyle(): GlassStyle {
    return this.settings.value.glass_style;
  }

  /** How the Fluid backdrop moves. */
  get fluidMotion(): FluidMotion {
    return this.settings.value.fluid_motion;
  }

  /** False, with the Pro sheet open, when `choice` needs Pro and it is off. */
  private allowed(choice: { backdrop?: Backdrop; glassStyle?: GlassStyle }): boolean {
    if (!needsPro(choice) || !this.pro || this.pro.active) return true;
    this.pro.sheet = true;
    return false;
  }

  chooseBackdrop(backdrop: Backdrop): boolean {
    if (!this.allowed({ backdrop })) return false;
    this.settings.update((draft) => (draft.style = backdrop));
    return true;
  }

  setGlassStyle(style: GlassStyle): boolean {
    if (!this.allowed({ glassStyle: style })) return false;
    this.settings.update((draft) => (draft.glass_style = style));
    return true;
  }

  setFluidMotion(motion: FluidMotion) {
    this.settings.update((draft) => (draft.fluid_motion = motion));
  }

  /** Marks the page for app.css: data-panel-material="frosted" only while menus are frosted. */
  private apply() {
    if (typeof document === 'undefined') return;
    document.documentElement.dataset.panelMaterial = materialInUse(this.settings.value.panel_material, this.solidOnly);
  }
}
