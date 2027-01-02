// Port of LyricTimeline::cursor, ::place and ::next_change (core/jf-lyrics/src/timeline.rs). Tested
// against tests/contract/lyrics-cursor.json; keep it in step with the Rust original (docs/ffi.md,
// "Drawing-time ports"). Times are milliseconds (u32).
//
// The cursor says what is being sung; the place says where the lyrics stay and which line is bright,
// in the pauses too (docs/lyrics-model.md, "The current line"). Every lyrics view follows the place.

/**
 * What a line is to the views: one with words, an instrumental the lyrics mark (shown as dots), or
 * only the end of the line before it (not shown).
 */
export type LineKind = 'Words' | 'Dots' | 'End';

/** The flat timeline arrays jf-lyrics builds (`LyricTimeline`, as serde writes it). */
export interface LyricTimeline {
  line_starts: number[];
  line_ends: number[];
  segment_starts: number[];
  segment_lines: number[];
  word_offsets: number[];
  word_starts: number[];
  word_ends: number[];
  /** The long notes, which swell while they are sung (v0.2.0, ADR-0059). */
  word_held: boolean[];
  line_kinds: LineKind[];
  place_starts: number[];
  place_lines: number[];
  place_current: boolean[];
}

/** Marks "no active line" in segment_lines, "no end" in line_ends and "before the first line" in
 *  place_lines. */
export const NO_LINE = 0xffffffff;

/** Position of the playhead in the lyrics. */
export interface LyricCursor {
  /** Index of the active line in `LyricDoc.lines`, or null before, between and after lines. */
  line: number | null;
  /** Index of the current word in that line's `words`, or null before its first word. */
  word: number | null;
  /** How much of the current word has been sung, 0 to 1. */
  wordProgress: number;
}

const NONE: LyricCursor = { line: null, word: null, wordProgress: 0 };

/** Where the lyrics stay at a time. */
export interface Place {
  /** Index of the line in `LyricDoc.lines`: the one being sung, and in a pause the one sung last;
   *  null before the first line. */
  line: number | null;
  /** Whether it is the current line, the bright one; false once it has dimmed in a long pause. */
  current: boolean;
}

const NOWHERE: Place = { line: null, current: false };

/** How many of the ascending elements in [lo, hi) are at most t (Rust's partition_point). */
function countAtMost(list: number[], lo: number, hi: number, t: number): number {
  let low = lo;
  let high = hi;
  while (low < high) {
    const mid = (low + high) >>> 1;
    if (list[mid] <= t) low = mid + 1;
    else high = mid;
  }
  return low - lo;
}

function at(list: number[], index: number): number | null {
  return index >= 0 && index < list.length ? list[index] : null;
}

/** The bounds of from..to in the list, or an empty range when they do not fit. */
function slice(list: number[], from: number, to: number): [number, number] {
  return from <= to && to <= list.length ? [from, to] : [0, 0];
}

function activeLine(tl: LyricTimeline, t: number): number | null {
  const k = countAtMost(tl.segment_starts, 0, tl.segment_starts.length, t);
  if (k === 0) return null;
  const line = at(tl.segment_lines, k - 1);
  return line === null || line === NO_LINE ? null : line;
}

/**
 * The cursor at `t`: two binary searches, cheap enough for every frame. A line is active when
 * `start <= t < end`; the active line that started last wins. The word is the last word of that
 * line with `start <= t`; its progress is `(t - start) / (end - start)` clamped to 0..1 (1 for
 * zero-length words).
 */
export function cursor(tl: LyricTimeline, t: number): LyricCursor {
  const line = activeLine(tl, t);
  if (line === null) return NONE;
  const from = at(tl.word_offsets, line);
  const to = at(tl.word_offsets, line + 1);
  if (from === null || to === null) return { line, word: null, wordProgress: 0 };
  const [lo, hi] = slice(tl.word_starts, from, to);
  const count = countAtMost(tl.word_starts, lo, hi, t);
  if (count === 0) return { line, word: null, wordProgress: 0 };
  const word = count - 1;
  const start = tl.word_starts[lo + word];
  const end = at(tl.word_ends, from + word) ?? start;
  const progress = end <= start ? 1 : Math.min(1, Math.max(0, Math.fround((t - start) / (end - start))));
  return { line, word, wordProgress: progress };
}

/** Where the lyrics stay at `t`: one binary search. */
export function place(tl: LyricTimeline, t: number): Place {
  const k = countAtMost(tl.place_starts, 0, tl.place_starts.length, t) - 1;
  const line = at(tl.place_lines, k);
  if (line === null || line === NO_LINE || k >= tl.place_current.length) return NOWHERE;
  return { line, current: tl.place_current[k] };
}

/**
 * Whether line `index` is one of the sung lines when the lyrics stay at `now` at `t`: the lines
 * before it, the line itself once it has dimmed, and a line after it that is over already (the
 * shorter of two voices at once, whose longer one goes on).
 */
export function isSung(tl: LyricTimeline, now: Place, index: number, t: number): boolean {
  if (now.line === null) return false;
  if (index === now.line) return !now.current;
  return index < now.line || tl.line_ends[index] <= t;
}

/** How many of line `index`'s words are over at `t`, from its start. */
export function wordsOver(tl: LyricTimeline, index: number, t: number): number {
  const from = at(tl.word_offsets, index);
  const to = at(tl.word_offsets, index + 1);
  if (from === null || to === null) return 0;
  const [lo, hi] = slice(tl.word_ends, from, to);
  let over = 0;
  while (lo + over < hi && tl.word_ends[lo + over] <= t) over += 1;
  return over;
}

/**
 * The earliest time after `t` at which the line or word changes, or the current word finishes;
 * null when nothing changes after `t`. A view that draws no word sweep sleeps until then; the place
 * changes at no other time.
 */
export function nextChange(tl: LyricTimeline, t: number): number | null {
  const k = countAtMost(tl.segment_starts, 0, tl.segment_starts.length, t);
  let next: number | null = at(tl.segment_starts, k);
  const line = activeLine(tl, t);
  if (line === null) return next;
  const from = at(tl.word_offsets, line);
  const to = at(tl.word_offsets, line + 1);
  if (from === null || to === null) return next;
  const [lo, hi] = slice(tl.word_starts, from, to);
  const count = countAtMost(tl.word_starts, lo, hi, t);
  if (lo + count < hi) {
    const start = tl.word_starts[lo + count];
    next = next === null ? start : Math.min(next, start);
  }
  if (count > 0) {
    const end = at(tl.word_ends, from + count - 1);
    if (end !== null && end > t && end !== NO_LINE) {
      next = next === null ? end : Math.min(next, end);
    }
  }
  return next;
}
