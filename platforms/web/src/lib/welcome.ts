// The welcome guide (ADR-0042; docs/ui.md, "Welcome Guide"): what it says for this build, and when
// it opens by itself. Whether it has been seen is a setting kept with the others (`welcome_seen`,
// as in the core); the guide opens once, when the page first opens with it off, and again from
// Settings › About › Welcome Guide….

/** A line of the guide's Jellyfesh Pro part about how Pro is unlocked. */
export type ProLine = 'preview' | 'code' | 'store' | 'storeCopies';

/** How Pro is unlocked, from the Pro slice: free in a Pro Preview build; else a code where the
 * build takes codes, and the store where one sells Pro (Jellyfesh Web is sold in none, so it says
 * the App Store and Google Play copies sell it in their store instead). */
export function proLines(pro: { preview: boolean; codes: boolean; stores?: readonly unknown[] }): ProLine[] {
  if (pro.preview) return ['preview'];
  const lines: ProLine[] = [];
  if (pro.codes) lines.push('code');
  lines.push(pro.stores && pro.stores.length > 0 ? 'store' : 'storeCopies');
  return lines;
}

/** The privacy sentence about a Jellyfesh Pro code: the public list's check, or, in a build made
 * with a Pro server (ADR-0043 §8), the device's sign-in with the server. */
export type CodeCheck = 'list' | 'server';

/** What the guide says a code sends, from the Pro slice's `signs_in`. */
export function codeCheck(pro: { signs_in?: boolean }): CodeCheck {
  return pro.signs_in ? 'server' : 'list';
}

/** Whether a guide opens when the page opens: until it has been seen, except in the end-to-end tests'
 * runs (`?e2e`), where it opens only when the address also asks for it (`&welcome`; the plugin guide
 * with `&plugins`). */
export function opensAtStart(seen: boolean, search: string, asked = 'welcome'): boolean {
  if (seen) return false;
  const query = new URLSearchParams(search);
  return !query.has('e2e') || query.has(asked);
}

/** Where Jellyfesh Web runs from: the page's address without its query and fragment. */
export function address(href: string): string {
  try {
    const url = new URL(href);
    return `${url.origin}${url.pathname}`;
  } catch {
    return '';
  }
}
