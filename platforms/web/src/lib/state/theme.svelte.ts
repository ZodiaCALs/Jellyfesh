// Misty in the page: every colour comes from the core's theme for one hue (the artwork's, or the
// one the person fixed), set as --jf-<name> custom properties next to the generated static tokens;
// the Artwork backdrop is the core's baked image (jf-palette: downsampled, blurred, tone-mapped and
// dithered once per track, never blurred per frame).
//
// The glass tints follow the Transparency setting (the core's glass_alpha). New colours crossfade
// over dur-4 (registered colour properties the browser interpolates), except while a slider is
// dragged, when they follow it at once. Nothing here runs per frame: only when the settings, the
// artwork or the system's appearance or motion preference change.

import type { Jf } from '../core/wasm';
import type { ImageRef, Theme as CoreTheme, Themes, WebSettings } from '../core/types';
import { analyseArtwork } from '../media/client';
import { type Movement, movementCss, movementOf, plan, setMovement } from '../motion';
import type { RelayConfig } from '../plugins/relay';
import { fetchDirect, fetchRelayed } from './artwork';
import { cssColour as rgba, fluidCss, inkOpacity, withGlassStyle, withTransparency } from './glass';
import type { GlassRecipe } from '../core/types';

export type Appearance = 'light' | 'dark';

/** Changes closer together than this are a slider being dragged: no crossfade. */
const BURST_MS = 150;

/** How long the last song's artwork may stand for the next one's while that is fetched. */
const STALE_MS = 400;

/** Artwork to show and take colours from. */
export type ArtworkSource =
  /** A picture of a source; `relay` when the source goes through one (its service refuses browsers). */
  | { kind: 'remote'; key: string; image: ImageRef; relay?: RelayConfig | null }
  | { kind: 'bytes'; key: string; bytes: Uint8Array; mime: string | null };

interface Analysed {
  /** What an <img> shows: an object URL of the bytes, or the remote URL when they cannot be read. */
  display: string | null;
  themes: Themes | null;
  backdrops: Map<string, string>;
  /** The Blurred Covers by appearance (docs/ui.md, ADR-0029 §6). */
  blurred: Map<string, string>;
  owned: string[];
}

/** A picture being read: first there to show, then with its colours. */
interface Reading {
  shown: Promise<string | null>;
  done: Promise<Analysed>;
}

const CACHE = 24;

/** `field.sky` → `--jf-sky`, `elevation.shadow-1.0` → `--jf-shadow-1-0` (as xtask's CSS target). */
export function cssName(token: string): string {
  const dot = token.indexOf('.');
  return `--jf-${token.slice(dot + 1).replaceAll('.', '-')}`;
}

export class Theme {
  /** The appearance in use. */
  appearance = $state<Appearance>('light');
  /** The colours in use (both appearances). */
  themes = $state.raw<Themes>() as Themes;
  /** The current artwork, ready for an <img>. */
  artwork = $state<string | null>(null);
  /** The baked backdrop of the current artwork for the appearance in use. */
  backdrop = $state<string | null>(null);
  /** The baked Blurred Cover of the current artwork for the appearance in use. */
  blurredCover = $state<string | null>(null);

  /** How much moves: the setting Animations, the system's wish and Reduce Motion and Transparency together
   *  (src/lib/motion.ts). */
  movement = $state<Movement>('lively');
  /** The system asks for less movement. */
  systemLess = $state(false);
  /** Nothing travels, and what shows that music plays (the aurora, Vinyl, Fluid, the level) stands still. */
  readonly reducedMotion = $derived(this.movement === 'fades' || this.movement === 'none');

  private settings: WebSettings;
  private system: MediaQueryList | null;
  private motion: MediaQueryList | null;
  private style: HTMLStyleElement;
  /** The movements the styles ask for, at the level in force (`movementCss`). */
  private moving: HTMLStyleElement;
  private cache = new Map<string, Analysed>();
  private currentKey: string | null = null;
  /** The pictures being read, by key. */
  private reading = new Map<string, Reading>();
  private lastApply = -Infinity;

  constructor(
    private readonly jf: Jf,
    settings: WebSettings,
  ) {
    this.settings = settings;
    this.system = typeof matchMedia === 'function' ? matchMedia('(prefers-color-scheme: dark)') : null;
    this.system?.addEventListener('change', () => this.apply());
    this.motion = typeof matchMedia === 'function' ? matchMedia('(prefers-reduced-motion: reduce)') : null;
    this.motion?.addEventListener('change', () => this.apply());
    this.style = document.createElement('style');
    this.style.id = 'jf-theme';
    this.moving = document.createElement('style');
    this.moving.id = 'jf-movement';
    document.head.append(this.style, this.moving);
    this.themes = this.fixedThemes();
    // The theme's colours and the Fluid backdrop's four (ADR-0039) crossfade alike.
    this.registerColours([...Object.keys(this.themes.light.colors), ...[0, 1, 2, 3].map((i) => `fluid.fluid-${i}`)]);
    this.apply(false);
  }

  /**
   * Registers the theme colours as typed properties, so the browser can interpolate them when a
   * theme changes (the crossfade), and lists them in the transition :root uses while fading.
   * Browsers without CSS.registerProperty switch colours at once.
   */
  private registerColours(tokens: string[]) {
    const names = tokens.map(cssName);
    if (typeof CSS === 'undefined' || typeof CSS.registerProperty !== 'function') return;
    for (const name of names) {
      try {
        CSS.registerProperty({ name, syntax: '<color>', inherits: true, initialValue: 'transparent' });
      } catch {
        // Already registered (a second Theme in the same page).
      }
    }
    const fade = document.createElement('style');
    fade.id = 'jf-theme-fade';
    fade.textContent = `:root[data-theme-fade]{transition:${names.map((name) => `${name} var(--mv-colours)`).join(',')}}`;
    document.head.append(fade);
  }

  /** The default or fixed hue's themes. */
  private fixedThemes(): Themes {
    const hue = this.settings.hue_source.kind === 'fixed' ? this.settings.hue_source.hue : 250;
    return JSON.parse(this.jf.theme_for_hue(hue));
  }

  /** The look's glass (alpha × this, 0–1; ADR-0020). */
  private glassScale = 1;

  /** The glass style's recipe (ADR-0039): its tints and alpha; the look sets its blur. */
  private glassRecipe: GlassRecipe | null = null;

  setGlass(scale: number, recipe: GlassRecipe | null = null) {
    if (scale === this.glassScale && JSON.stringify(recipe) === JSON.stringify(this.glassRecipe)) return;
    this.glassScale = scale;
    this.glassRecipe = recipe;
    this.apply(false);
  }

  setSettings(settings: WebSettings) {
    this.settings = settings;
    this.refresh();
  }

  /** The artwork of what plays now (`null`: none). */
  async setArtwork(source: ArtworkSource | null) {
    const key = source?.key ?? null;
    if (key === this.currentKey) return;
    this.currentKey = key;
    if (!source) {
      this.refresh();
      return;
    }
    const cached = this.cache.get(source.key);
    if (cached) {
      // Most recently used last.
      this.cache.delete(source.key);
      this.cache.set(source.key, cached);
      this.refresh();
      return;
    }
    // Until the new picture is there the last one stays, so that one takes the other's place; not for long,
    // as it is another song's. The old colours stay until the new ones are there (no flash of the default hue).
    const { shown, done } = this.read(source);
    const stale = setTimeout(() => {
      if (this.currentKey === source.key) this.artwork = null;
    }, STALE_MS);
    const picture = await shown;
    clearTimeout(stale);
    if (this.currentKey === source.key) this.artwork = picture;
    await done;
    if (this.currentKey === source.key) this.refresh();
  }

  /** Reads the artwork of the song that follows, so that it is there when that song starts. */
  prepare(source: ArtworkSource) {
    if (!this.cache.has(source.key)) this.read(source);
  }

  private read(source: ArtworkSource): Reading {
    const { key } = source;
    const running = this.reading.get(key);
    if (running) return running;
    const result: Analysed = { display: null, themes: null, backdrops: new Map(), blurred: new Map(), owned: [] };
    const picture = this.fetchPicture(source, result);
    const done = picture
      .then((blob) => (blob ? this.analyse(blob, result) : undefined))
      .then(() => {
        this.reading.delete(key);
        this.remember(key, result);
        return result;
      });
    const reading = { shown: picture.then(() => result.display), done };
    this.reading.set(key, reading);
    return reading;
  }

  /** The picture's bytes, and what an <img> shows of it, decoded: it is drawn in the frame it comes in. */
  private async fetchPicture(source: ArtworkSource, result: Analysed): Promise<Blob | null> {
    let blob: Blob | null = null;
    if (source.kind === 'bytes') {
      blob = new Blob([source.bytes as BlobPart], source.mime ? { type: source.mime } : {});
    } else {
      const headers = source.image.headers.map((h) => [h.name, h.value] as [string, string]);
      // The colours need the pixels: through the relay, or with CORS from the image's server.
      blob = source.relay ? await fetchRelayed(source.relay, source.image.url, headers) : await fetchDirect(source.image.url, headers);
      // No CORS for images on this server: show it, without its colours.
      if (!blob && source.image.headers.length === 0 && !source.relay) result.display = source.image.url;
    }
    if (blob) {
      result.display = URL.createObjectURL(blob);
      result.owned.push(result.display);
    }
    if (result.display) {
      const image = new Image();
      image.referrerPolicy = 'no-referrer';
      image.src = result.display;
      // One that cannot be drawn is shown as such, as before.
      await image.decode().catch(() => undefined);
    }
    return blob;
  }

  private async analyse(blob: Blob, result: Analysed) {
    try {
      const analysed = await analyseArtwork(blob, ['light', 'dark']);
      result.themes = analysed.themes;
      for (const [appearance, png] of analysed.backdrops) {
        const url = URL.createObjectURL(png);
        result.owned.push(url);
        result.backdrops.set(appearance, url);
      }
      for (const [appearance, png] of analysed.blurred) {
        const url = URL.createObjectURL(png);
        result.owned.push(url);
        result.blurred.set(appearance, url);
      }
    } catch {
      // Not an image the browser can decode: no colours from it.
    }
  }

  private remember(key: string, analysed: Analysed) {
    this.cache.set(key, analysed);
    while (this.cache.size > CACHE) {
      const [oldest, entry] = this.cache.entries().next().value as [string, Analysed];
      if (oldest === this.currentKey) break;
      this.cache.delete(oldest);
      for (const url of entry.owned) URL.revokeObjectURL(url);
    }
  }

  /** Recomputes the colours and backdrop from the settings and the current artwork. */
  refresh() {
    const current = this.currentKey ? this.cache.get(this.currentKey) : undefined;
    const fromArtwork = this.settings.hue_source.kind === 'artwork' && current?.themes;
    this.themes = fromArtwork ? current!.themes! : this.fixedThemes();
    if (this.currentKey === null) this.artwork = null;
    else if (current) this.artwork = current.display;
    this.apply();
  }

  /** What moves from now on, for the page's scripts and its styles. */
  private move() {
    this.systemLess = this.motion?.matches ?? false;
    const movement = movementOf(this.settings.animations, this.systemLess, false, this.settings.reduce_effects);
    const css = movementCss(setMovement(movement));
    if (this.moving.textContent !== css) this.moving.textContent = css;
    this.movement = movement;
    document.documentElement.dataset.movement = movement;
    document.documentElement.dataset.motion = this.reducedMotion ? 'reduced' : 'full';
  }

  /**
   * Sets the custom properties and attributes for the appearance in use. A change crossfades when
   * `animate` (`plan().colours`), unless it follows another within BURST_MS, as while a slider is dragged.
   */
  apply(animate = true) {
    this.move();
    const now = typeof performance === 'object' ? performance.now() : 0;
    const fade = animate && now - this.lastApply > BURST_MS && plan().colours !== null;
    this.lastApply = now;
    const choice = this.settings.appearance;
    this.appearance = choice === 'system' ? (this.system?.matches ? 'dark' : 'light') : choice;
    const theme: CoreTheme = this.themes[this.appearance];
    // Reduce motion and transparency makes glass solid wherever it is used.
    const transparency = this.settings.reduce_effects ? 0 : this.settings.transparency;
    // The look's glass scales the glass tints' alpha (the Transparency setting and Reduce
    // Transparency still win: solid stays solid).
    const glass = this.settings.reduce_effects ? 1 : this.glassScale;
    // The glass style's tints and alpha come first; the Transparency setting still wins.
    const styled = withGlassStyle(theme.colors, this.settings.reduce_effects ? null : this.glassRecipe);
    const colors = withTransparency(styled, transparency, (a, t) => this.jf.glass_alpha(a, t) * glass);
    let css = ':root{';
    for (const [token, colour] of Object.entries(colors)) css += `${cssName(token)}:${rgba(colour)};`;
    css += fluidCss(this.themes.fluid?.[this.appearance]);
    css += `--jf-hue:${theme.hue};`;
    // The lyric inks as opacities of ink-90 (LyricsPane fades lines with opacity, not colour).
    css += `--jf-lyrics-dim:${inkOpacity(colors, 'ink.ink-50').toFixed(3)};`;
    css += `--jf-lyrics-dim-sung:${inkOpacity(colors, 'ink.ink-30').toFixed(3)};}`;
    const root = document.documentElement;
    // Set before the colours change, so the change starts (or skips) the transition.
    root.toggleAttribute('data-theme-fade', fade);
    this.style.textContent = css;
    root.dataset.appearance = this.appearance;
    root.dataset.effects = this.settings.reduce_effects ? 'reduced' : 'full';
    // Gradual Change (ADR-0051), for every lyrics view and the small windows, which copy the root's marks.
    root.dataset.lyrics = this.settings.lyrics_gradual ? 'gradual' : 'plain';
    root.style.colorScheme = this.appearance;
    const current = this.currentKey ? this.cache.get(this.currentKey) : undefined;
    this.backdrop = current?.backdrops.get(this.appearance) ?? null;
    this.blurredCover = current?.blurred.get(this.appearance) ?? null;
    const sky = theme.colors['field.sky'];
    if (sky) {
      for (const meta of document.querySelectorAll<HTMLMetaElement>('meta[name="theme-color"]')) {
        meta.content = rgba(sky);
        meta.removeAttribute('media');
      }
    }
  }
}
