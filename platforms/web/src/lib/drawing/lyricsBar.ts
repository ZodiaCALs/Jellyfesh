// Port of jf_core::lyrics_bar (core/jf-core/src/timing.rs, ADR-0022 §6): what the one-line lyrics
// bar in the player bar, the mini player and Desktop Lyrics show at a time. Tested against
// tests/contract/lyrics-bar.json, as the Swift, Kotlin and C# ports are; keep it in step with the
// Rust original (docs/ffi.md, "Drawing-time ports"). Times are milliseconds (u32).

import { cursor, type LyricTimeline, NO_LINE, place } from './lyricCursor';

export interface LyricsBar {
  /** Where the lyrics stay: in a pause the last line until the next one starts; null before the
   *  first. */
  line: number | null;
  /** The next line with words to start; before the first line, the first one. */
  next: number | null;
  /** Each word of `line`, from 0 (still to come) to 1 (sung); all 1 in the pause after it. */
  words: number[];
  /** 0–1 through `line`, for lines without word timing; 1 in the pause after it. */
  lineProgress: number;
  /** Whether `line` is the current one: false once it has dimmed in a long pause. */
  current: boolean;
  /** Whether `line` is an instrumental the lyrics mark, shown as dots. */
  dots: boolean;
}

/** How many of the ascending elements of `list` are at most `t` (Rust's partition_point). */
function startedBy(list: number[], t: number): number {
  let low = 0;
  let high = list.length;
  while (low < high) {
    const mid = (low + high) >>> 1;
    if (list[mid] <= t) low = mid + 1;
    else high = mid;
  }
  return low;
}

/** The lyrics bar at `t` (ms): two binary searches and one pass over a line's words. */
export function lyricsBar(tl: LyricTimeline, t: number): LyricsBar {
  const { line, current } = place(tl, t);
  let next: number | null = null;
  for (let i = startedBy(tl.line_starts, t); i < tl.line_starts.length; i += 1) {
    if (tl.line_starts[i] !== NO_LINE && tl.line_kinds[i] === 'Words') {
      next = i;
      break;
    }
  }
  if (line === null) return { line, next, words: [], lineProgress: 0, current: false, dots: false };
  // In a pause the line is over, however late its words are said to end.
  const over = cursor(tl, t).line !== line;
  const share = (start: number, end: number) =>
    over || t >= end ? 1 : t < start ? 0 : Math.fround((t - start) / (end - start));
  const words: number[] = [];
  const from = tl.word_offsets[line];
  const to = tl.word_offsets[line + 1];
  if (from !== undefined && to !== undefined) {
    for (let w = from; w < to; w += 1) {
      const start = tl.word_starts[w];
      // A word without a length is sung once it starts.
      words.push(!over && t < start ? 0 : share(start, Math.max(tl.word_ends[w], start)));
    }
  }
  const ownEnd = tl.line_ends[line];
  const end = ownEnd !== undefined && ownEnd !== NO_LINE ? ownEnd : next === null ? null : tl.line_starts[next];
  return {
    line,
    next,
    words,
    lineProgress: end !== null ? share(tl.line_starts[line], end) : over ? 1 : 0,
    current,
    dots: tl.line_kinds[line] === 'Dots',
  };
}
