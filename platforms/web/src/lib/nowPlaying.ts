// Now Playing's rules for the page (ADR-0038): when the translation button shows, and what it and
// its key do; and the lyrics' timeline in a song whose length is known. Pure apart from the settings
// it changes, so they are unit tested.

import type { App } from './app';
import type { Lyrics } from './core/types';
import type { Jf } from './core/wasm';

/** `lyrics` in a song that ends at `endMs` (null: not known), which only the pause after the last
 *  line needs. */
export function untilEnd(jf: Pick<Jf, 'lyric_timeline'>, lyrics: Lyrics, endMs: number | null): Lyrics {
  const end = endMs === null ? undefined : Math.max(0, Math.round(endMs));
  return { ...lyrics, timeline: JSON.parse(jf.lyric_timeline(JSON.stringify(lyrics.doc), end)) };
}

/** The translation button shows while the song's lyrics have a translation track with a line. */
export function hasTranslation(lyrics: Lyrics | null): boolean {
  return lyrics?.doc.tracks.some((track) => track.kind === 'translation' && Object.keys(track.lines).length > 0) ?? false;
}

/** The lyrics of the song playing, once they are ready. */
export function playingLyrics(app: App): Lyrics | null {
  return app.player.lyrics.status === 'ready' ? app.player.lyrics.lyrics : null;
}

/**
 * Show Translations (the button and the T key): switches the setting Settings › Appearance ›
 * Lyrics › Show Translations has, while the song has a translation; false (and nothing changes)
 * otherwise, as the button is hidden then.
 */
export function toggleTranslations(app: App): boolean {
  if (!hasTranslation(playingLyrics(app))) return false;
  app.settings.update((draft) => (draft.show_translation = !draft.show_translation));
  return true;
}
