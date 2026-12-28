// Where the lyrics stay at a time, and which line is bright: the rule every lyrics view on the web
// follows (the Lyrics pane, the lyrics bar, the mini player, the Artwork layout's line and Desktop
// Lyrics). The core's cursor knows the line being sung; this says what happens between two lines.
//
// The line just sung stays the current one until the next begins, so nothing changes while a
// singer breathes. Only a long gap lets it dim, as the lines before it are:
//
// * A gap the lyrics mark as instrumental, with a timed line without text (jf-lyrics keeps those),
//   of MARKED_GAP_MS or more: its dots are the current line until the next one.
// * A gap without a mark, of LONG_GAP_MS or more: the lyrics stay where they are, with no line lit.
//
// In a shorter gap a line without text only says when the line before it ends (many LRC files have
// one after every line), so it is not shown. After the last line the song's end closes the gap, and
// there are no dots: they say that more is coming.
//
// Worked out once for a song's lyrics; every change of place is one of the timeline's own
// (`nextChange`), so a view needs no timer of its own for it. Times are milliseconds.

import { cursor, type LyricTimeline, NO_LINE } from './lyricCursor';
import { type LyricsBar, lyricsBar } from './lyricsBar';

/** The shortest gap the lyrics mark that shows as an instrumental. */
export const MARKED_GAP_MS = 4_000;
/** The shortest gap without a mark in which the line before it dims. */
export const LONG_GAP_MS = 8_000;

/** What a line is to the views. */
export type LyricLineKind =
  /** A line with text (or background vocals). */
  | 'words'
  /** An instrumental the lyrics mark, shown as dots. */
  | 'dots'
  /** Only the end of the line before it: not shown. */
  | 'end';

/** Where the lyrics stay. */
export interface LyricPlace {
  /** An index into `LyricDoc.lines`; null before the first line. */
  line: number | null;
  /** Whether that line is the current one; false once it has dimmed in a long gap. */
  current: boolean;
}

export interface LyricPlaces {
  /** Each line's kind, by its index. */
  kinds: LyricLineKind[];
  /** When each place begins, ascending; `places` has the same length. */
  starts: number[];
  places: LyricPlace[];
}

const NOWHERE: LyricPlace = { line: null, current: false };

/** The places of `lines` (`LyricDoc.lines`) through a song that ends at `endMs`, if that is known. */
export function lyricPlaces(
  lines: readonly { text: string; background?: readonly unknown[] }[],
  tl: LyricTimeline,
  endMs: number | null,
): LyricPlaces {
  const blank = lines.map((line) => line.text === '' && !line.background?.length);
  const kinds: LyricLineKind[] = blank.map((is) => (is ? 'end' : 'words'));
  const starts: number[] = [];
  const places: LyricPlace[] = [];
  const put = (from: number, line: number | null, current: boolean) => {
    const last = places[places.length - 1];
    if (last && last.line === line && last.current === current) return;
    starts.push(from);
    places.push({ line, current });
  };

  const { segment_starts: from, segment_lines: active } = tl;
  const sung = (k: number) => active[k] !== NO_LINE && !blank[active[k]];
  /** The line that was sung last. */
  let held: number | null = null;
  let k = 0;
  while (k < from.length) {
    if (sung(k)) {
      held = active[k];
      put(from[k], held, true);
      k += 1;
      continue;
    }
    // A gap: to the next line with text, or to the end of the song.
    const start = from[k];
    let mark: number | null = null;
    let markedAt = 0;
    for (; k < from.length && !sung(k); k += 1) {
      if (mark === null && active[k] !== NO_LINE) {
        mark = active[k];
        markedAt = from[k];
      }
    }
    const outro = k === from.length;
    const end = outro ? (endMs ?? Number.POSITIVE_INFINITY) : from[k];
    if (mark !== null && !outro && end - markedAt >= MARKED_GAP_MS) {
      kinds[mark] = 'dots';
      if (start < markedAt) put(start, held, held !== null);
      put(markedAt, mark, true);
    } else {
      put(start, held, held !== null && end - start < LONG_GAP_MS);
    }
  }
  return { kinds, starts, places };
}

/** The place at `t`: a binary search. */
export function placeAt(places: LyricPlaces, t: number): LyricPlace {
  let low = 0;
  let high = places.starts.length;
  while (low < high) {
    const mid = (low + high) >>> 1;
    if (places.starts[mid] <= t) low = mid + 1;
    else high = mid;
  }
  return low === 0 ? NOWHERE : places.places[low - 1];
}

/**
 * Whether line `index` has been sung when the lyrics stay at `place` at `t`: the lines before it,
 * the line itself once it has dimmed, and a line after it that is over already (the shorter of two
 * voices at once, whose longer one goes on).
 */
export function isSung(tl: LyricTimeline, place: LyricPlace, index: number, t: number): boolean {
  if (place.line === null) return false;
  if (index === place.line) return !place.current;
  return index < place.line || tl.line_ends[index] <= t;
}

/** What a one-line lyrics view shows: the core's `LyricsBar`, by the same rule between lines. */
export interface PlacedBar extends LyricsBar {
  /** Whether `line` is the current one; false in a long gap, where it has dimmed. */
  current: boolean;
  /** Whether `line` is an instrumental, shown as dots. */
  dots: boolean;
}

/** The one-line lyrics at `t`. `next` is the next line with text to begin. */
export function placedBar(tl: LyricTimeline, places: LyricPlaces, t: number): PlacedBar {
  const { line, current } = placeAt(places, t);
  let next: number | null = null;
  for (let i = line === null ? 0 : line + 1; i < places.kinds.length; i += 1) {
    if (places.kinds[i] === 'words' && tl.line_starts[i] !== NO_LINE && tl.line_starts[i] > t) {
      next = i;
      break;
    }
  }
  if (line === null) return { line, next, words: [], lineProgress: 0, current: false, dots: false };
  const dots = places.kinds[line] === 'dots';
  if (cursor(tl, t).line === line) return { ...lyricsBar(tl, t), next, current, dots };
  // Between two lines: every word of the line just sung is over.
  const words = Array<number>(Math.max(0, (tl.word_offsets[line + 1] ?? 0) - (tl.word_offsets[line] ?? 0))).fill(1);
  return { line, next, words, lineProgress: words.length === 0 ? 0 : 1, current, dots };
}
