// How the words of a line light as they are sung (ADR-0059; docs/ui.md, "The lyrics' menu, and words one by
// one"): all at once, or each at its time; filling or not; rising and, held, swelling. From the settings and how
// much moves. The distances and times are the plan's (src/lib/motion.ts, `word`), the times of the words the
// timeline's.

import type { WebSettings } from '../core/types';
import type { Movement } from '../motion';

export interface WordLight {
  /** `line`: the whole line at its start; `word`: each word at its own; `fill`: each from its start to its end. */
  light: 'line' | 'word' | 'fill';
  /** A word goes up as it begins (Words Rise). */
  rises: boolean;
  /** The letters of a long note swell (Long Notes Grow). */
  grows: boolean;
}

const AT_ONCE: WordLight = { light: 'line', rises: false, grows: false };

export function wordLight(settings: Pick<WebSettings, 'word_by_word' | 'word_rise' | 'word_grow'>, movement: Movement): WordLight {
  // With less movement asked for, the whole line lights as it did before.
  if (!settings.word_by_word || movement === 'fades') return AT_ONCE;
  if (movement === 'none') return { ...AT_ONCE, light: 'word' };
  const lively = movement === 'lively';
  return { light: 'fill', rises: lively && settings.word_rise, grows: lively && settings.word_grow };
}

/** When the letters of a long note swell, ms after its start: each for the same while, the first with the word,
 *  the last one's end with the word's. `share`: how much of the word one letter takes. */
export function swells(letters: number, length: number, share: number): { at: number[]; each: number } {
  const each = letters > 1 ? length * share : length;
  const step = letters > 1 ? (length - each) / (letters - 1) : 0;
  return { at: Array.from({ length: letters }, (_, index) => index * step), each };
}

/** A letter of a word as the font sets it there. */
export interface LetterSpot {
  text: string;
  /** Where it starts, and how wide it is, of the text's size. */
  x: number;
  width: number;
  /** What the font moves it by beside the letter before it (its kerning), of the text's size: a letter in a box
   *  of its own stands there only with this. */
  kern: number;
}

/** How large the text is measured: the canvas rounds less of it. */
const MEASURED = 100;
const spots = new Map<string, LetterSpot[]>();
let canvas: CanvasRenderingContext2D | null | undefined;

/**
 * Where the letters of a word stand, in a font (`<weight> <families>`) with this much room between letters (of
 * the text's size). Measured once; where nothing can be measured every letter takes the same room.
 */
export function letterSpots(letters: string[], font: string, spacing: number): LetterSpot[] {
  const key = `${font}\u001f${spacing}\u001f${letters.join('\u001f')}`;
  const known = spots.get(key);
  if (known) return known;
  if (canvas === undefined) canvas = typeof document === 'undefined' ? null : document.createElement('canvas').getContext('2d');
  const [weight, ...families] = font.split(' ');
  if (canvas) canvas.font = `${weight} ${MEASURED}px ${families.join(' ')}`;
  const width = (text: string) => (canvas ? canvas.measureText(text).width / MEASURED : [...text].length);
  let sofar = '';
  let end = 0;
  const found = letters.map((text, index): LetterSpot => {
    sofar += text;
    const own = width(text);
    const all = width(sofar);
    const kern = index === 0 ? 0 : all - end - own;
    end = all;
    return { text, x: all - own + index * spacing, width: own + spacing, kern };
  });
  if (spots.size > 2000) spots.clear();
  spots.set(key, found);
  return found;
}
