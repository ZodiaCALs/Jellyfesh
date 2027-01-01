// The looks of v0.1.1 (ADR-0039) in Jellyfesh Web: the interface font (presets, common stacks and
// the device's fonts, each falling back to the system's font), the glass styles (tints, alpha,
// blur and saturation from jf-web's recipes), the Fluid backdrop's motion as CSS animations (the
// core's formula), and what needs Jellyfesh Pro.

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import * as jf from '../../generated/wasm/jf_web.js';
import type { FluidSpec, Themes, WebSettings } from '../../src/lib/core/types';
import { fluidAt, fluidTiming } from '../../src/lib/fluid';
import {
  canListDeviceFonts,
  COMMON_STACKS,
  fontChoices,
  measureAvailable,
  queryInstalledFamilies,
  quoteFamily,
  stackFor,
  titleOf,
} from '../../src/lib/fonts';
import { fluidCss, GLASS_TINTS, type Rgba, withGlassStyle } from '../../src/lib/state/glass';
import { lookCss, lookInputs, type LookValue, scaledTokens } from '../../src/lib/state/look.svelte';
import type { Settings } from '../../src/lib/state/settings.svelte';
import { BACKDROPS, FLUID_MOTIONS, GLASS_STYLES, needsPro, Surfaces } from '../../src/lib/state/surfaces.svelte';

const TOKENS = scaledTokens(readFileSync(fileURLToPath(new URL('../../generated/tokens.css', import.meta.url)), 'utf8'));
const SYSTEM = 'system-ui, sans-serif';
const PRESETS = [
  { value: 'system', title: 'System' },
  { value: 'rounded', title: 'Rounded' },
  { value: 'serif', title: 'Serif' },
  { value: 'mono', title: 'Monospaced' },
];

beforeAll(() => {
  const wasm = fileURLToPath(new URL('../../generated/wasm/jf_web_bg.wasm', import.meta.url));
  jf.initSync({ module: readFileSync(wasm) });
});

const settings = (change: Partial<WebSettings> = {}): WebSettings => ({ ...JSON.parse(new jf.Core(1, 2).settings()), ...change });
const resolve = (inputs: object, look?: object): LookValue =>
  JSON.parse(jf.resolve_look(look ? JSON.stringify(look) : undefined, look ? 'org.jellyfesh.customize' : undefined, JSON.stringify(inputs)));

describe('the interface font', () => {
  it('offers the presets, the common stacks, then the device’s fonts once each', () => {
    const choices = fontChoices(PRESETS, ['Zapfino', 'Avenir Next', 'Inter', 'Inter', ' ', 'Georgia'], '', SYSTEM, 'ui-monospace');
    expect(choices.slice(0, 4).map((c) => c.value)).toEqual(['system', 'rounded', 'serif', 'mono']);
    expect(choices.filter((c) => c.kind === 'common')).toHaveLength(COMMON_STACKS.length);
    // Georgia and Avenir Next are common stacks already; the device adds the rest, sorted.
    expect(choices.filter((c) => c.kind === 'device').map((c) => c.value)).toEqual(['Inter', 'Zapfino']);
    expect(choices[0].stack).toBe(SYSTEM);
    expect(choices[3].stack).toBe(`ui-monospace, ${SYSTEM}`);
  });

  it('finds fonts by any part of their name, without case or accents', () => {
    const titles = (q: string) => fontChoices(PRESETS, ['Café Sans', 'Inter'], q, SYSTEM, 'm').map((c) => c.title);
    expect(titles('cafe')).toEqual(['Café Sans']);
    expect(titles('SERIF')).toEqual(['Serif']);
    expect(titles('georg')).toEqual(['Georgia']);
    expect(titles('nothing like it')).toEqual([]);
  });

  it('ends every stack with the system’s font, so a missing one falls back', () => {
    expect(stackFor('Inter', SYSTEM)).toBe(`"Inter", ${SYSTEM}`);
    expect(stackFor('Georgia', SYSTEM).startsWith('"Georgia", "DejaVu Serif"')).toBe(true);
    expect(stackFor('Georgia', SYSTEM).endsWith(SYSTEM)).toBe(true);
    expect(stackFor('  ', SYSTEM)).toBe(SYSTEM);
    expect(quoteFamily('A "quoted" \\ name')).toBe('"A \\"quoted\\" \\\\ name"');
    expect(titleOf('serif', PRESETS)).toBe('Serif');
    expect(titleOf('Inter', PRESETS)).toBe('Inter');
  });

  it('measures whether a family is on the device', () => {
    // A family draws like its generic fallback only when it is missing.
    const widths = (installed: string[]) => (font: string) => {
      const family = /"([^"]+)"/.exec(font)?.[1];
      return family && installed.includes(family) ? 100 + family.length : font.includes('monospace') ? 80 : 90;
    };
    expect(measureAvailable('Inter', widths(['Inter']))).toBe(true);
    expect(measureAvailable('Inter', widths([]))).toBe(false);
    // A common stack is there when any of its families is.
    expect(measureAvailable('Georgia', widths(['DejaVu Serif']))).toBe(true);
  });

  it('lists the device’s families only where the browser can', async () => {
    expect(canListDeviceFonts({})).toBe(false);
    const scope = { queryLocalFonts: async () => [{ family: 'Inter' }, { family: 'Inter' }, { family: 'Zapfino' }] };
    expect(canListDeviceFonts(scope)).toBe(true);
    expect(await queryInstalledFamilies(scope)).toEqual(['Inter', 'Zapfino']);
    const refusing = { queryLocalFonts: async () => Promise.reject(new DOMException('denied', 'NotAllowedError')) };
    await expect(queryInstalledFamilies(refusing)).rejects.toThrow();
    expect(await queryInstalledFamilies({})).toEqual([]);
  });

  it('applies the family Typeface names, after the plugin’s look, and only with it', () => {
    const inputs = JSON.parse(lookInputs(settings(), true, { font: 'Inter', shortcuts: {} }));
    const look = resolve(inputs, { typeface: 'Serif' });
    expect(look.font_family).toBe('Inter');
    expect(lookCss(look, TOKENS, SYSTEM)).toContain(`--jf-font-sans:"Inter", ${SYSTEM};`);
    // Without the plugin's look (Pro off), the tokens' own font.
    expect(resolve(inputs).font_family).toBeNull();
    expect(lookCss(resolve(inputs), TOKENS, SYSTEM)).not.toContain('--jf-font-sans');
    // A preset is the plugin's typeface, as before.
    const serif = resolve(JSON.parse(lookInputs(settings(), true, null)), { typeface: 'Serif' });
    expect(lookCss(serif, TOKENS, SYSTEM)).toMatch(/--jf-font-sans:ui-serif/);
  });

  it('is the lyrics’ too until they have one of their own (ADR-0059)', () => {
    const css = (change: Partial<WebSettings>, typeface?: string) => {
      const inputs = JSON.parse(lookInputs(settings(change), true, null));
      return lookCss(resolve(inputs, typeface ? { typeface } : undefined), TOKENS, SYSTEM);
    };
    expect(css({})).not.toContain('--jf-lyrics-font');
    expect(css({}, 'Serif')).not.toContain('--jf-lyrics-font');
    expect(css({ lyrics_font: 'serif' })).toMatch(/--jf-lyrics-font:ui-serif/);
    expect(css({ lyrics_font: 'Inter' })).toContain(`--jf-lyrics-font:"Inter", ${SYSTEM};`);
    // The system's own, while the page has another.
    expect(css({ lyrics_font: 'system' }, 'Rounded')).toContain(`--jf-lyrics-font:${SYSTEM};`);
    // No stack names the property it is the value of: that would leave the page without a font.
    expect(css({}, 'Rounded')).toMatch(/--jf-font-sans:ui-rounded[^;]*system-ui, sans-serif;/);
    expect(css({}, 'Rounded')).not.toContain('var(--jf-font-sans)');
  });

  it('has the lyrics’ weight and colour from the settings while Pro is on', () => {
    const chosen = settings({ lyrics_weight: 'heavy', lyrics_colour: { kind: 'custom', rgb: 0x00a0ff } });
    const css = (pro: boolean) => lookCss(resolve(JSON.parse(lookInputs(chosen, pro, null))), TOKENS, SYSTEM);
    expect(css(true)).toContain('--jf-lyrics-line-weight:800;');
    expect(css(true)).toContain('--jf-lyrics-highlight:#00a0ff;');
    expect(css(false)).toContain('--jf-lyrics-line-weight:700;');
    expect(css(false)).toContain('--jf-lyrics-highlight:var(--jf-ink-90);');
  });

  it('reads the family from Customize’s settings with jf-web', () => {
    const schema = JSON.stringify({
      type: 'object',
      properties: { typeface: { type: 'string', format: 'font', oneOf: [{ const: 'system', title: 'System' }], default: 'system' } },
    });
    expect(jf.look_font_family(schema, JSON.stringify({ typeface: 'Avenir Next' }))).toBe('Avenir Next');
    expect(jf.look_font_family(schema, JSON.stringify({ typeface: 'system' }))).toBeUndefined();
  });
});

describe('glass styles', () => {
  const themes = (): Themes => JSON.parse(jf.theme_for_hue(250));

  it('scale the grades’ alpha and use their own tints', () => {
    const colors = themes().light.colors as Record<string, Rgba>;
    const smoked = resolve({ glass_style: 'smoked', pro: true }).glass_recipe;
    expect(smoked.tint).toBe('glass-styles.smoke');
    const styled = withGlassStyle(colors, smoked);
    for (const name of GLASS_TINTS) {
      expect(styled[name].slice(0, 3)).toEqual(colors['glass-styles.smoke'].slice(0, 3));
      expect(Math.abs(styled[name][3] - Math.min(255, colors[name][3] * smoked.alpha))).toBeLessThanOrEqual(1);
    }
    expect(styled['accent.accent']).toEqual(colors['accent.accent']);
    // Standard changes nothing; Clear keeps the grades' colours, thinner.
    expect(withGlassStyle(colors, resolve({ pro: true }).glass_recipe)).toEqual(colors);
    const clear = withGlassStyle(colors, resolve({ glass_style: 'clear', pro: true }).glass_recipe);
    expect(clear['glass.tint-veil'].slice(0, 3)).toEqual(colors['glass.tint-veil'].slice(0, 3));
    expect(clear['glass.tint-veil'][3]).toBeLessThan(colors['glass.tint-veil'][3]);
    expect(withGlassStyle(colors, null)).toBe(colors);
  });

  it('scale the blur and set the saturation behind the glass', () => {
    const deep = resolve({ glass_style: 'deep', pro: true });
    const css = lookCss(deep, TOKENS, SYSTEM);
    expect(css).toContain(`--jf-glass-veil-blur:${(32 * deep.glass_recipe.blur).toFixed(2)}px;`);
    expect(css).toContain(`--jf-glass-sat:${deep.glass_recipe.saturation};`);
    expect(lookCss(resolve({ pro: true }), TOKENS, SYSTEM)).not.toContain('--jf-glass-sat');
  });

  it('need Pro, as the Fluid backdrop does', () => {
    const off = resolve({ glass_style: 'milky', backdrop: 'fluid', fluid_motion: 'lively', pro: false });
    expect([off.glass_style, off.backdrop, off.fluid]).toEqual(['standard', 'artwork', null]);
    const on = resolve({ glass_style: 'milky', backdrop: 'fluid', fluid_motion: 'lively', pro: true });
    expect([on.glass_style, on.backdrop, on.fluid?.motion]).toEqual(['milky', 'fluid', 'lively']);
    expect(needsPro({ backdrop: 'fluid' })).toBe(true);
    expect(needsPro({ glassStyle: 'standard' })).toBe(false);
    expect(GLASS_STYLES.filter((s) => needsPro({ glassStyle: s }))).toHaveLength(5);
    expect(BACKDROPS.filter((b) => needsPro({ backdrop: b }))).toEqual(['fluid']);
  });

  it('are tried without Pro, as every look is (ADR-0046)', () => {
    const current = settings();
    const tried: string[] = [];
    const store = {
      value: current,
      update() {
        throw new Error('looks are tried, not saved');
      },
      tryLooks(change: (draft: WebSettings) => void) {
        change(current);
        tried.push(`${current.glass_style} ${current.style} ${current.fluid_motion}`);
      },
      onChange: () => () => {},
    } as unknown as Settings;
    const surfaces = new Surfaces(store);
    surfaces.setGlassStyle('frosted');
    surfaces.chooseBackdrop('fluid');
    surfaces.setFluidMotion('calm');
    expect(tried).toEqual(['frosted artwork flowing', 'frosted fluid flowing', 'frosted fluid calm']);
    expect(FLUID_MOTIONS).toEqual(['calm', 'flowing', 'lively']);
  });
});

describe('the Fluid backdrop', () => {
  const spec = (motion: string): FluidSpec => resolve({ backdrop: 'fluid', fluid_motion: motion, pro: true }).fluid!;

  it('moves each glow as the core’s path says', () => {
    for (const glow of spec('flowing').glows) {
      // The animations' waves agree with the core's eight keyframes.
      glow.path.forEach((key, k) => {
        const at = fluidAt(glow, (glow.period_ms * k) / glow.path.length);
        expect(at.dx).toBeCloseTo(key.dx, 4);
        expect(at.dy).toBeCloseTo(key.dy, 4);
        expect(at.scale).toBeCloseTo(key.scale, 4);
      });
      const t = fluidTiming(glow);
      expect(t.half).toBeCloseTo(glow.period_ms / 2, 3);
      expect(t.delayX).toBeLessThanOrEqual(0);
      expect(t.delayX).toBeGreaterThan(-glow.period_ms);
    }
  });

  it('is slower when Calm and quicker when Lively', () => {
    const periods = (m: string) => spec(m).glows.map((g) => g.period_ms);
    expect(Math.min(...periods('calm'))).toBeGreaterThan(Math.max(...periods('lively')));
    expect(spec('calm').glows[0].travel_x).toBeLessThan(spec('lively').glows[0].travel_x);
  });

  it('takes its colours from the theme', () => {
    const themes: Themes = JSON.parse(jf.theme_for_hue(30));
    expect(themes.fluid?.light).toHaveLength(4);
    expect(themes.fluid!.dark.every((c) => c[3] === 255)).toBe(true);
    const css = fluidCss(themes.fluid!.dark);
    expect(css).toMatch(/^--jf-fluid-0:rgb\(\d+ \d+ \d+\);--jf-fluid-1:/);
    expect(fluidCss(undefined)).toBe('');
  });
});
