// What moves from one place to another once, when a new version first opens in a browser.

import type { LyricsColour, LyricsWeightChoice } from './core/types';
import type { Jf } from './core/wasm';
import type { Store } from './plugins/storage';
import type { Settings } from './state/settings.svelte';

const LYRICS = 'lyricsLookCarriedOver';
const CUSTOMIZE = 'org.jellyfesh.customize';

/**
 * v0.2.0: the lyrics' weight and colour were Customize's, and are the page's own (ADR-0059 §2). Once, what the
 * person had chosen there, still in the plugin's stored settings (`stored`), becomes the page's, where nothing was
 * chosen yet; the plugin's new version drops it with its next change.
 */
export async function carryLyricsOver(
  jf: Pick<Jf, 'lyrics_from_customize'>,
  store: Pick<Store, 'getGlobal' | 'setGlobal'>,
  settings: Settings,
  stored: (plugin: string) => Record<string, unknown> | null | undefined,
) {
  if (await store.getGlobal<boolean>(LYRICS)) return;
  const had = stored(CUSTOMIZE);
  if (had) {
    const { lyrics_weight, lyrics_colour } = JSON.parse(jf.lyrics_from_customize(JSON.stringify(had))) as {
      lyrics_weight: LyricsWeightChoice | null;
      lyrics_colour: LyricsColour | null;
    };
    if (lyrics_weight || lyrics_colour) {
      settings.update((draft) => {
        draft.lyrics_weight ??= lyrics_weight;
        draft.lyrics_colour ??= lyrics_colour;
      });
    }
  }
  await store.setGlobal(LYRICS, true);
}
