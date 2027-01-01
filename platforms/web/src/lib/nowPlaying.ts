// Now Playing's rules for the page (ADR-0038): when the translation button shows, and what it and
// its key do; the lyrics' timeline in a song whose length is known, and with their words estimated. Pure
// apart from the settings it changes, so they are unit tested.

import type { App } from './app';
import type { Lyrics, WebSettings } from './core/types';
import type { Jf } from './core/wasm';

/** `lyrics` in a song that ends at `endMs` (null: not known), which only the pause after the last
 *  line needs. */
export function untilEnd(jf: Pick<Jf, 'lyric_timeline'>, lyrics: Lyrics, endMs: number | null): Lyrics {
  const end = endMs === null ? undefined : Math.max(0, Math.round(endMs));
  return { ...lyrics, timeline: JSON.parse(jf.lyric_timeline(JSON.stringify(lyrics.doc), end)) };
}

/**
 * `lyrics` with the times of their words estimated (Estimate the Words, ADR-0059 §4), for lyrics that have them
 * for their lines only; null for any others. What was found stays as it was: this is only drawn.
 */
export function estimated(jf: Pick<Jf, 'estimated_lyrics'>, lyrics: Lyrics, endMs: number | null): Lyrics | null {
  if (!lyrics.synced || lyrics.doc.timing !== 'line') return null;
  const end = endMs === null ? undefined : Math.max(0, Math.round(endMs));
  const guess = JSON.parse(jf.estimated_lyrics(JSON.stringify(lyrics.doc), end)) as Pick<Lyrics, 'doc' | 'timeline'> | null;
  return guess && { ...lyrics, ...guess };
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

/** What the lyrics' menu changes (ADR-0059), which its Reset puts back. */
const LYRICS_LOOK = [
  'lyrics_scale',
  'lyrics_font',
  'lyrics_weight',
  'lyrics_colour',
  'word_by_word',
  'word_rise',
  'word_grow',
  'word_estimate',
  'lyrics_align',
  'show_translation',
  'show_romanization',
  'lyrics_gradual',
] as const;

/** Whether anything of the lyrics' look is another than `first` has it (`Settings.defaults`). */
export function lyricsLookChanged(first: WebSettings, settings: WebSettings): boolean {
  return LYRICS_LOOK.some((key) => JSON.stringify(settings[key]) !== JSON.stringify(first[key]));
}

/** Reset to Defaults: the lyrics look as at first. */
export function resetLyricsLook(first: WebSettings, draft: WebSettings) {
  for (const key of LYRICS_LOOK) Object.assign(draft, { [key]: structuredClone(first[key]) });
}
