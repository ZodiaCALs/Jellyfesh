// Which key a `keydown` event is (docs/shortcut-keys.md, "Reading a key press"). The core reads it and has
// the rules for keyboard layouts; the page tells it what the event says and, where the browser knows, what
// the key types alone on the person's layout.

import type { ShortcutChord } from './core/types';
import type { Jf } from './core/wasm';

/** The page runs on a Mac, whose keys are its own (⌘ in Ctrl's place). */
export const MAC = typeof navigator !== 'undefined' && /Mac|iPhone|iPad/.test(navigator.platform || navigator.userAgent);

/** Chromium's `navigator.keyboard`: what each key types alone, by its code. */
interface KeyboardApi {
  getLayoutMap(): Promise<ReadonlyMap<string, string>>;
}

let layout: ReadonlyMap<string, string> | null = null;

async function readLayout() {
  const keyboard = (navigator as Navigator & { keyboard?: KeyboardApi }).keyboard;
  layout = (await keyboard?.getLayoutMap().catch(() => null)) ?? null;
}

/** Reads the person's keyboard layout, now and each time the page gets the focus back: it may have been
 *  changed meanwhile. */
export function followLayout() {
  void readLayout();
  addEventListener('focus', () => void readLayout());
}

/** The key `event` is, as `shortcut_for` and `choose_shortcut` take it (JSON). */
export function pressedKey(jf: Pick<Jf, 'pressed_key'>, event: KeyboardEvent, mac = MAC, keys = layout): string {
  return jf.pressed_key(
    JSON.stringify({
      key: event.key,
      code: event.code,
      ctrl: event.ctrlKey,
      meta: event.metaKey,
      alt: event.altKey,
      shift: event.shiftKey,
      alt_graph: event.getModifierState('AltGraph'),
      layout: keys?.get(event.code) ?? '',
    }),
    mac,
  );
}

/** A key's caps in a sentence: `⇧⌘K` on a Mac, `Ctrl+Shift+K` elsewhere. `space` is the word for that key. */
export function keysText(chord: Pick<ShortcutChord, 'caps'>, space: string, mac = MAC): string {
  return chord.caps.map((cap) => (cap === 'Space' ? space : cap)).join(mac ? '' : '+');
}
