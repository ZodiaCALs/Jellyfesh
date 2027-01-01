// The look (ADR-0020; docs/ui.md "The Look slice"): the first enabled appearance plugin's look
// while Pro is active, asked for again when it, its version or its settings change; the
// Luminous defaults otherwise. jf-web resolves it (core/jf-web/src/look.rs, after the core's);
// this applies it live: corner radii, glass, the aurora, typeface, text size, density, the lyrics'
// weight and highlight as custom properties (lyrics have no glow, ADR-0038 §1), and the places,
// Home, Now Playing and the mini-player through `value`. From v0.1.1 (ADR-0039) also the font the
// plugin's Typeface names (a family, after the common stacks, ending with the system's font), the
// glass style's blur and saturation (its tints are the theme's: theme.svelte.ts) and the Now
// Playing backdrop to draw (Fluid needs Pro, like the glass styles), and the vinyl record while the
// Vinyl setting is on and Pro is active (ADR-0038 §4); from v0.1.2 the mini player's window, every
// length of it, with this look's corners and text size (ADR-0049), and from v0.2.0 the lyrics' own font
// (for everyone), weight and colour (Pro; ADR-0059), which win over the plugin's look: settings of the
// page, resolved again when they change. The page's shortcut keys are in the look, too (ADR-0052): its own,
// or the ones the plugin's settings choose. While looks are tried (ADR-0046) the tried Pro looks show without Pro,
// and the appearance plugin's look is the one it gives for its tried settings (asked with
// `lookFor`, one call at a time while a slider moves), Pro or not.

import tokens from '../../../generated/tokens.css?raw';
import type { BackdropStyle, FluidSpec, GlassRecipe, GlassStyle, MiniWindow, Shortcut, TrialUnlocks, WebSettings } from '../core/types';
import type { Jf } from '../core/wasm';
import { PRESET_FACES, stackFor } from '../fonts';
import { MAC } from '../keys';
import type { HomeSection, MiniPlayerStyle, NowPlayingLayout, Place } from '../look';
import type { Plugin, PluginHost } from '../plugins/host';
import type { Pro } from './pro.svelte';
import { NO_UNLOCKS, type Settings } from './settings.svelte';

export interface LookValue {
  corner_scale: number;
  glass: number;
  aurora: number;
  typeface: 'System' | 'Rounded' | 'Serif' | 'Mono';
  text_scale: number;
  density: 'Compact' | 'Standard' | 'Roomy';
  density_scale: number;
  /** How heavy the lyrics are, and the colour of the words already sung: the settings' while Pro is active
   *  or they are tried (ADR-0059), else the plugin's look's. */
  lyrics_weight: 'Regular' | 'Medium' | 'Semibold' | 'Bold' | 'Heavy';
  lyrics_highlight: 'Artwork' | 'Accent' | { Custom: number };
  /** The lyrics' typeface and family: what the settings name, else the page's own. */
  lyrics_typeface: LookValue['typeface'];
  lyrics_font_family: string | null;
  sidebar: Place[];
  home: HomeSection[];
  now_playing: NowPlayingLayout;
  mini_player: MiniPlayerStyle;
  customized: boolean;
  plugin: string | null;
  /** The interface font the plugin's Typeface names (a family), or null for `typeface`. */
  font_family: string | null;
  /** The glass style to draw (Standard while Pro is off). */
  glass_style: GlassStyle;
  glass_recipe: GlassRecipe;
  /** The Now Playing backdrop to draw (Fluid reads as Artwork while Pro is off). */
  backdrop: BackdropStyle;
  /** While the backdrop is Fluid: how its glows move. */
  fluid: FluidSpec | null;
  /** Now Playing's artwork as a turning record: the Vinyl setting while Pro is active. */
  vinyl: boolean;
  /** The mini player's window (ADR-0049): Settings › Appearance › Mini Player with this look. */
  mini_window: MiniWindow;
  /** Every command with the keys it has now, in the order to list them (ADR-0052). */
  shortcuts: Shortcut[];
}

/** The tokens a look scales, with their base values (px), from the generated tokens' text. The
 * pill radius (r-full) is not one: capsules and circles stay round at every corner scale, as on the
 * Mac and Linux. */
export function scaledTokens(text: string): { radii: [string, number][]; spaces: [string, number][]; blurs: [string, number][] } {
  const px = (pattern: RegExp) => [...text.matchAll(pattern)].map((m) => [m[1], Number(m[2])] as [string, number]);
  return {
    radii: px(/(--jf-(?:radius-r-(?!full)[a-z0-9]+|artwork-radius-[a-z]+|player-mini-radius)):\s*([0-9.]+)px/g),
    spaces: px(/(--jf-space-s\d+):\s*([0-9.]+)px/g),
    blurs: px(/(--jf-glass-(?:[a-z]+-)?blur(?:-[a-z]+)?):\s*([0-9.]+)px/g),
  };
}
const TOKENS = scaledTokens(tokens);
/** The tokens' own interface stack: every chosen font falls back to it. */
const SYSTEM_SANS = /--jf-font-sans:\s*([^;]+);/.exec(tokens)?.[1]?.trim() ?? 'system-ui, sans-serif';

/** The CSS for a typeface, or for a family in its place: the chosen faces, then the system's own; null
 *  for the system's alone. */
function stackOf(typeface: LookValue['typeface'], family: string | null, system: string): string | null {
  if (family) return stackFor(family, system);
  if (typeface === 'Mono') return 'var(--jf-font-mono)';
  const faces = PRESET_FACES[typeface.toLowerCase()];
  return faces ? `${faces}, ${system}` : null;
}
/** The tokens' monospaced stack, for what cannot read a custom property. */
const MONO = /--jf-font-mono:\s*([^;]+);/.exec(tokens)?.[1]?.trim() ?? 'ui-monospace, monospace';
const WEIGHTS: Record<LookValue['lyrics_weight'], number> = { Regular: 400, Medium: 500, Semibold: 600, Bold: 700, Heavy: 800 };

/** The lyrics' weight and font as a canvas takes them (`700 Georgia, serif`), to measure their letters. */
export function lyricsFace(look: LookValue, system = SYSTEM_SANS): string {
  const stack = stackOf(look.lyrics_typeface, look.lyrics_font_family, system) ?? system;
  return `${WEIGHTS[look.lyrics_weight]} ${stack.replace('var(--jf-font-mono)', MONO)}`;
}

/** The custom properties for a look (the defaults change nothing the tokens set). */
export function lookCss(look: LookValue, scaled = TOKENS, system = SYSTEM_SANS): string {
  let css = ':root{';
  if (look.corner_scale !== 1) for (const [name, px] of scaled.radii) css += `${name}:${(px * look.corner_scale).toFixed(2)}px;`;
  if (look.density_scale !== 1) for (const [name, px] of scaled.spaces) css += `${name}:${(px * look.density_scale).toFixed(2)}px;`;
  // Blur × the look's glass × the glass style's (ADR-0039).
  const blur = look.glass * (look.glass_recipe?.blur ?? 1);
  if (blur !== 1) for (const [name, px] of scaled.blurs) css += `${name}:${(px * blur).toFixed(2)}px;`;
  if (look.glass_recipe && look.glass_recipe.saturation !== 1.75) css += `--jf-glass-sat:${look.glass_recipe.saturation};`;
  css += `--jf-look-glass:${look.glass};`;
  css += `--jf-field-aurora-strength:${look.aurora};`;
  css += `--jf-text-scale:${look.text_scale};`;
  // A family from Typeface (a common stack, or the family, then the system's font), else the preset.
  const face = stackOf(look.typeface, look.font_family, system);
  if (face) css += `--jf-font-sans:${face};`;
  // The lyrics' own, where it is another one than the page's (app.css: the page's without it).
  const lyrics = stackOf(look.lyrics_typeface, look.lyrics_font_family, system) ?? system;
  if (lyrics !== (face ?? system)) css += `--jf-lyrics-font:${lyrics};`;
  css += `--jf-lyrics-line-weight:${WEIGHTS[look.lyrics_weight]};`;
  const highlight = look.lyrics_highlight;
  css +=
    highlight === 'Artwork'
      ? '--jf-lyrics-highlight:var(--jf-ink-90);'
      : highlight === 'Accent'
        ? '--jf-lyrics-highlight:var(--jf-accent-text);'
        : `--jf-lyrics-highlight:#${highlight.Custom.toString(16).padStart(6, '0')};`;
  return `${css}}`;
}

/** What the look takes from the plugin's settings, which are not in the look it gives: the family its
 *  Typeface names (ADR-0039), and the keys its shortcut settings choose (ADR-0052). */
export interface PluginInputs {
  font: string | null;
  shortcuts: Record<string, string>;
}

/** Those of `settings`, by the plugin's schema. */
export function pluginInputs(jf: Pick<Jf, 'look_font_family' | 'look_shortcuts'>, schema: unknown, settings: unknown): PluginInputs {
  const [text, values] = [JSON.stringify(schema), JSON.stringify(settings)];
  return { font: jf.look_font_family(text, values) ?? null, shortcuts: JSON.parse(jf.look_shortcuts(text, values)) };
}

/** What the look takes from the page's settings and Pro (jf-web's LookInputs), what it takes from the
 *  plugin's settings, and what a trial of looks shows without Pro (ADR-0046). */
export function lookInputs(
  settings: WebSettings,
  pro: boolean,
  plugin: PluginInputs | null,
  unlocks: TrialUnlocks = NO_UNLOCKS,
  mac = MAC,
): string {
  return JSON.stringify({
    font_family: plugin?.font ?? null,
    shortcuts: plugin?.shortcuts ?? {},
    mac,
    glass_style: settings.glass_style,
    backdrop: settings.style,
    fluid_motion: settings.fluid_motion,
    vinyl: settings.vinyl === true,
    mini_player: settings.mini_player,
    lyrics_font: settings.lyrics_font,
    lyrics_weight: settings.lyrics_weight,
    lyrics_colour: settings.lyrics_colour,
    pro,
    unlocks,
  });
}

/** An appearance plugin's look (checked, JSON), its id, and what else its settings give. */
interface PluginLook {
  look: string;
  plugin: string;
  inputs: PluginInputs;
}

export class Look {
  value = $state.raw<LookValue>() as LookValue;
  private key = '';
  private readonly style: HTMLStyleElement | null;
  /** The plugin's last look (checked) and its id, and what else its settings give. */
  private plugged: PluginLook | null = null;
  /** The look the appearance plugin gives for the settings being tried (ADR-0046), and for which. */
  private tried: (PluginLook & { settings: string }) | null = null;
  /** A `lookFor` call is running; `triedAgain`: settings were tried meanwhile. */
  private asking = false;
  private triedAgain = false;
  /** The settings the last resolve took, so other changes resolve nothing again. */
  private shown = '';

  constructor(
    private readonly jf: Jf,
    private readonly host: PluginHost,
    private readonly pro: Pro,
    private readonly settings: Settings,
  ) {
    this.style = typeof document === 'undefined' ? null : document.head.appendChild(document.createElement('style'));
    if (this.style) this.style.id = 'jf-look';
    this.resolve();
    host.onChange(() => void this.refresh());
    pro.onChange(() => void this.refresh());
    settings.onChange(() => {
      if (this.inputs() !== this.shown) this.resolve();
    });
    settings.onTrialChange(() => void this.tryLook());
  }

  /** The look that shows: the one for the tried settings while they are tried, else the plugin's. */
  private current(): PluginLook | null {
    return this.tried ?? this.plugged;
  }

  private inputs(): string {
    return lookInputs(this.settings.value, this.pro.active, this.current()?.inputs ?? null, this.settings.trialUnlocks());
  }

  /** Resolves the look again from the plugin's last look, the settings and Pro. */
  private resolve() {
    const inputs = this.inputs();
    this.shown = inputs;
    const current = this.current();
    this.set(JSON.parse(this.jf.resolve_look(current?.look, current?.plugin, inputs)));
  }

  /** The appearance plugin in charge, Pro or not (a look tried without Pro shows, ADR-0046). */
  private inCharge(): Plugin | undefined {
    return this.host.plugins.find((p) => p.state.enabled && !p.blocked && p.declares('Appearance'));
  }

  /**
   * The trial changed: asks the plugin in charge for its look with its tried settings (one call at
   * a time; settings tried meanwhile are asked for next), or drops the tried look once they are
   * no longer tried.
   */
  private async tryLook() {
    const wanted = this.settings.triedPlugin();
    const plugin = wanted ? this.inCharge() : undefined;
    if (!wanted || !plugin || plugin.id !== wanted.id) {
      if (this.tried) {
        this.tried = null;
        this.resolve();
      } else if (this.inputs() !== this.shown) {
        this.resolve();
      }
      return;
    }
    const settings = JSON.stringify(wanted.settings);
    if (this.tried?.settings === settings) return;
    if (this.asking) {
      this.triedAgain = true;
      return;
    }
    this.asking = true;
    try {
      const look = await plugin.lookFor(wanted.settings);
      const still = this.settings.triedPlugin();
      if (still && still.id === plugin.id) {
        const inputs = pluginInputs(this.jf, plugin.info?.settings_schema ?? {}, wanted.settings);
        this.tried = { look: JSON.stringify(look), plugin: plugin.id, inputs, settings };
        this.resolve();
      }
    } catch {
      // The plugin refused these settings: the look shown stays.
    } finally {
      this.asking = false;
    }
    if (this.triedAgain) {
      this.triedAgain = false;
      await this.tryLook();
    }
  }

  /** Keep is about to save the trial: the look for its plugin settings becomes the plugin's look, so
   *  nothing flickers while the plugin is asked again with them stored (with Pro). */
  adoptTried(pro: boolean) {
    if (pro && this.tried) this.plugged = { look: this.tried.look, plugin: this.tried.plugin, inputs: this.tried.inputs };
  }

  /** The vinyl record's switch (Now Playing's Vinyl button): without Pro, the Pro sheet. */
  toggleVinyl() {
    if (!this.pro.active) {
      this.pro.sheet = true;
      return;
    }
    this.settings.update((draft) => (draft.vinyl = !this.value.vinyl));
  }

  /** The appearance plugin in charge: the first enabled one that runs, while Pro is active. */
  private active(): Plugin | undefined {
    if (!this.pro.active) return undefined;
    return this.host.plugins.find((p) => p.state.enabled && !p.blocked && p.declares('Appearance'));
  }

  /** Asks the plugin again when it, its version or its settings changed (and Pro, for the rest). */
  async refresh() {
    const plugin = this.active();
    const key = plugin ? `${plugin.id}\u0000${plugin.info?.version ?? plugin.entry.version}\u0000${JSON.stringify(plugin.state.settings ?? null)}` : '';
    if (key === this.key) {
      // Pro may have changed the glass style and the backdrop.
      if (this.inputs() !== this.shown) this.resolve();
      return;
    }
    this.key = key;
    if (!plugin) {
      this.plugged = null;
      this.resolve();
      return;
    }
    try {
      const look = await plugin.look();
      if (this.key !== key) return;
      // Typeface's family (plugin API 1.6) and the shortcut keys (1.7) are read from the settings, not from
      // the plugin's look.
      const inputs = pluginInputs(this.jf, plugin.info?.settings_schema ?? {}, plugin.settings);
      this.plugged = { look: JSON.stringify(look), plugin: plugin.id, inputs };
      this.resolve();
    } catch {
      if (this.key === key) {
        this.plugged = null;
        this.resolve();
      }
    }
  }

  private listeners = new Set<(look: LookValue) => void>();

  onChange(listener: (look: LookValue) => void): () => void {
    this.listeners.add(listener);
    listener(this.value);
    return () => this.listeners.delete(listener);
  }

  private set(value: LookValue) {
    this.value = value;
    this.apply();
    for (const listener of this.listeners) listener(value);
  }

  private apply() {
    if (this.style) this.style.textContent = lookCss(this.value);
  }
}
