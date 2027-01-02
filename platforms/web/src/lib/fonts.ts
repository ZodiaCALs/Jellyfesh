// The interface font in Jellyfesh Web (ADR-0039): Customize's Typeface is a font setting
// (`"format": "font"`, plugin API 1.6) whose value is one of its presets (System, Rounded, Serif,
// Monospaced) or a font's family name. The web offers the presets, a list of common font stacks
// (each named after its first family, which is the value kept), and, where the browser has the
// Local Font Access API (Chrome and Edge on a computer, after the person allows it), the fonts
// installed on the device. A family the device lacks falls back to the system's own font: the
// stack always ends with it. Pure functions, except `queryInstalledFamilies` and
// `measureAvailable`, which take the browser's objects.

/** A font the picker offers: what it shows and keeps, and the CSS it applies. */
export interface FontChoice {
  /** The setting's value: a preset's id, or a family name. */
  value: string;
  /** What the picker shows (a preset's title, or the family name). */
  title: string;
  /** The CSS font-family list it applies, ending with the system's font. */
  stack: string;
  kind: 'preset' | 'common' | 'device';
}

/** Quotes a family name for CSS (`"Avenir Next"`). */
export function quoteFamily(name: string): string {
  return `"${name.replace(/["\\]/g, '\\$&')}"`;
}

/**
 * Common font stacks, named after their first family: each list goes on to the faces most like
 * it on other systems, so a stack shows something close almost everywhere. Ours, by kind.
 */
export const COMMON_STACKS: readonly [string, readonly string[]][] = [
  ['Helvetica Neue', ['Helvetica Neue', 'Helvetica', 'Arial', 'Liberation Sans']],
  ['Arial', ['Arial', 'Liberation Sans', 'Helvetica', 'Nimbus Sans']],
  ['Verdana', ['Verdana', 'DejaVu Sans', 'Geneva', 'Tahoma']],
  ['Trebuchet MS', ['Trebuchet MS', 'Lucida Grande', 'Lucida Sans Unicode', 'DejaVu Sans']],
  ['Segoe UI', ['Segoe UI Variable Text', 'Segoe UI', 'Selawik']],
  ['Avenir Next', ['Avenir Next', 'Avenir', 'Montserrat', 'Segoe UI']],
  ['Gill Sans', ['Gill Sans', 'Gill Sans MT', 'Calibri', 'Cantarell']],
  ['Futura', ['Futura', 'Century Gothic', 'URW Gothic', 'Trebuchet MS']],
  ['Optima', ['Optima', 'Candara', 'Noto Sans', 'Segoe UI']],
  ['Roboto', ['Roboto', 'Noto Sans', 'Droid Sans']],
  ['Noto Sans', ['Noto Sans', 'Noto Sans CJK SC', 'Noto Sans CJK JP', 'Roboto']],
  ['Ubuntu', ['Ubuntu', 'Cantarell', 'Noto Sans']],
  ['Georgia', ['Georgia', 'DejaVu Serif', 'Gelasio', 'Times New Roman']],
  ['Times New Roman', ['Times New Roman', 'Times', 'Liberation Serif', 'Nimbus Roman']],
  ['Palatino', ['Palatino', 'Palatino Linotype', 'Book Antiqua', 'URW Palladio L']],
  ['Charter', ['Charter', 'Bitstream Charter', 'Sitka Text', 'Cambria']],
  ['Baskerville', ['Baskerville', 'Baskerville Old Face', 'Libre Baskerville']],
  ['Garamond', ['Garamond', 'EB Garamond', 'Apple Garamond', 'Cormorant Garamond']],
  ['Menlo', ['Menlo', 'Consolas', 'DejaVu Sans Mono', 'Liberation Mono']],
  ['Courier New', ['Courier New', 'Courier', 'Liberation Mono', 'Nimbus Mono PS']],
];

/** The CSS for a preset, or `null` for System (the tokens' own stack). */
export const PRESET_FACES: Record<string, string | null> = {
  system: null,
  rounded: 'ui-rounded, "SF Pro Rounded", "Hiragino Maru Gothic ProN", "Arial Rounded MT Bold"',
  serif: 'ui-serif, "New York", Georgia, "Noto Serif", "Songti SC", "Hiragino Mincho ProN", serif',
  mono: null,
};

/**
 * The font-family list for a value: a common stack by its name, else the family itself; then the
 * system's own font (`system`, the tokens' `--jf-font-sans`), so a missing family falls back to it.
 */
export function stackFor(value: string, system: string): string {
  const name = value.trim();
  if (!name) return system;
  const common = COMMON_STACKS.find(([title]) => title === name);
  const families = common ? common[1] : [name];
  return `${families.map(quoteFamily).join(', ')}, ${system}`;
}

/** Every family a value names (a common stack's, or the family alone). */
export function familiesOf(value: string): string[] {
  const common = COMMON_STACKS.find(([title]) => title === value.trim());
  return common ? [...common[1]] : [value.trim()];
}

/**
 * The picker's choices: the presets (the schema's `oneOf`, in its order), the common stacks, then
 * the device's families (sorted, each once, leaving out those already offered), filtered by
 * `query` (any part of the title, case and accents aside).
 */
export function fontChoices(
  presets: { value: string; title: string; stack?: string }[],
  device: string[],
  query: string,
  system: string,
  mono: string,
): FontChoice[] {
  const out: FontChoice[] = [];
  for (const p of presets) {
    const face = p.value === 'mono' ? mono : PRESET_FACES[p.value];
    out.push({ value: p.value, title: p.title, stack: p.stack ?? (face ? `${face}, ${system}` : system), kind: 'preset' });
  }
  const seen = new Set(out.map((c) => c.value.toLowerCase()));
  for (const [name] of COMMON_STACKS) {
    seen.add(name.toLowerCase());
    out.push({ value: name, title: name, stack: stackFor(name, system), kind: 'common' });
  }
  const families = [...new Set(device.map((f) => f.trim()).filter((f) => f && f.length <= 128))]
    .filter((f) => !seen.has(f.toLowerCase()))
    .sort((a, b) => a.localeCompare(b));
  for (const name of families) out.push({ value: name, title: name, stack: stackFor(name, system), kind: 'device' });
  const wanted = fold(query);
  return wanted ? out.filter((c) => fold(c.title).includes(wanted) || fold(c.value).includes(wanted)) : out;
}

/** Text compared without case or accents. */
function fold(text: string): string {
  return text.normalize('NFKD').replace(/\p{M}/gu, '').toLowerCase().trim();
}

/** The title to show for a value: a preset's, else the family name. */
export function titleOf(value: string, presets: { value: string; title: string }[]): string {
  return presets.find((p) => p.value === value)?.title ?? value;
}

/** Whether this browser can list the device's fonts (the Local Font Access API). */
export function canListDeviceFonts(scope: object = globalThis): boolean {
  return 'queryLocalFonts' in scope;
}

/** What `queryLocalFonts` gives for each face. */
interface LocalFontData {
  family: string;
}

/**
 * The family names of the fonts installed on the device, through the Local Font Access API: the
 * browser asks the person first (permission `local-fonts`), and needs a click to ask. Throws when
 * the person or the browser refuses.
 */
export async function queryInstalledFamilies(scope: object = globalThis): Promise<string[]> {
  const query = (scope as { queryLocalFonts?: () => Promise<LocalFontData[]> }).queryLocalFonts;
  if (typeof query !== 'function') return [];
  const fonts = await query.call(scope);
  return [...new Set(fonts.map((f) => f.family))];
}

/**
 * Whether any family of `value` is on the device, by drawing text in it beside a generic family:
 * a missing family draws as the generic one. `measure(font)` is the width of a sample text drawn
 * with the CSS font shorthand `font` (a canvas's `measureText`).
 */
export function measureAvailable(value: string, measure: (font: string) => number): boolean {
  return familiesOf(value).some((family) =>
    ['monospace', 'serif'].some((generic) => measure(`32px ${quoteFamily(family)}, ${generic}`) !== measure(`32px ${generic}`)),
  );
}
