// The current line, in the pauses too (docs/lyrics-model.md), as the lyrics views read it from the
// real core's timeline (jf-web's lyrics_from_file and lyric_timeline, built by `npm run wasm`):
// invented lines as LRC and TTML, with short and long pauses, instrumentals the lyrics mark, an
// intro, an end and two voices at once.

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import * as jf from '../../generated/wasm/jf_web.js';
import type { Lyrics } from '../../src/lib/core/types';
import { isSung, type LyricTimeline, nextChange, place, wordsOver } from '../../src/lib/drawing/lyricCursor';
import { lyricsBar } from '../../src/lib/drawing/lyricsBar';
import { untilEnd } from '../../src/lib/nowPlaying';

beforeAll(() => {
  const wasm = fileURLToPath(new URL('../../generated/wasm/jf_web_bg.wasm', import.meta.url));
  jf.initSync({ module: readFileSync(wasm) });
});

function read(text: string, name: string): Lyrics {
  return JSON.parse(jf.lyrics_from_file(new TextEncoder().encode(text), name)) as Lyrics;
}

const lrc = (...lines: string[]) => read(lines.join('\n'), 'Song.lrc');

/** TTML with a `<p>` per line: when it begins and ends, in seconds, and its content. */
const ttml = (...lines: [number, number, string][]) =>
  read(
    `<tt xmlns="http://www.w3.org/ns/ttml" xmlns:ttm="http://www.w3.org/ns/ttml#metadata"><body><div>${lines
      .map(([begin, end, content]) => `<p begin="${begin}s" end="${end}s">${content}</p>`)
      .join('')}</div></body></tt>`,
    'Song.ttml',
  );

/** The views' answers for a song that lasts `endMs`. */
function views(lyrics: Lyrics, endMs: number | null = null) {
  const { doc, timeline } = untilEnd(jf, lyrics, endMs);
  return {
    timeline,
    kinds: timeline.line_kinds,
    at: (t: number) => place(timeline, t),
    /** The lines' looks at `t`: + current, - sung, . to come. */
    look: (t: number) =>
      doc.lines
        .map((_, i) => {
          const now = place(timeline, t);
          if (now.current && now.line === i) return '+';
          return isSung(timeline, now, i, t) ? '-' : '.';
        })
        .join(''),
    bar: (t: number) => lyricsBar(timeline, t),
  };
}

describe('how much of a line was sung', () => {
  it('counts the words that are over, from the line’s start', () => {
    const { timeline } = views(lrc('[00:01.00]<00:01.00>Morning <00:02.00>light <00:03.00>comes<00:04.00>', '[00:04.00]Evening tide'));
    expect([0, 1000, 1999, 2000, 3500, 4000, 9000].map((t) => wordsOver(timeline, 0, t))).toEqual([0, 0, 0, 1, 2, 3, 3]);
    // A line without timed words, and one the lyrics do not have.
    expect(wordsOver(timeline, 1, 9000)).toBe(0);
    expect(wordsOver(timeline, 7, 9000)).toBe(0);
  });
});

describe('between two lines', () => {
  it('the line just sung stays the current one until the next begins', () => {
    const { at, look } = views(ttml([1, 3, 'Morning light'], [5, 7, 'Evening tide'], [7, 9, 'Night']));
    expect(at(999)).toEqual({ line: null, current: false });
    expect(look(999)).toBe('...');
    expect(look(1_000)).toBe('+..');
    expect(look(2_999)).toBe('+..');
    // The pause from 3 s to 5 s changes nothing.
    expect(look(3_000)).toBe('+..');
    expect(look(4_999)).toBe('+..');
    expect(look(5_000)).toBe('-+.');
    expect(look(7_000)).toBe('--+');
  });

  it('dims in a pause of 8 seconds or more, and the lyrics stay where they are', () => {
    const { at, look } = views(ttml([1, 3, 'Morning light'], [11, 13, 'Evening tide']));
    expect(look(2_999)).toBe('+.');
    expect(at(3_000)).toEqual({ line: 0, current: false });
    expect(look(3_000)).toBe('-.');
    expect(look(10_999)).toBe('-.');
    expect(look(11_000)).toBe('-+');
    const shorter = views(ttml([1, 3, 'Morning light'], [10.999, 13, 'Evening tide']));
    expect(shorter.look(10_998)).toBe('+.');
  });
});

describe('an instrumental the lyrics mark with a line without text', () => {
  it('is the current line, as dots, while it lasts', () => {
    const { kinds, at, look } = views(lrc('[00:01.00]Morning light', '[00:03.00]', '[00:07.00]Evening tide'));
    expect(kinds).toEqual(['Words', 'Dots', 'Words']);
    expect(look(2_999)).toBe('+..');
    expect(at(3_000)).toEqual({ line: 1, current: true });
    expect(look(3_000)).toBe('-+.');
    expect(look(7_000)).toBe('--+');
  });

  it('only ends the line before it when it is short: the line stays current and there are no dots', () => {
    const { kinds, look } = views(lrc('[00:01.00]Morning light', '[00:03.00]', '[00:06.90]Evening tide'));
    expect(kinds).toEqual(['Words', 'End', 'Words']);
    expect(look(3_000)).toBe('+..');
    expect(look(6_899)).toBe('+..');
    expect(look(6_900)).toBe('--+');
  });

  it('starts where the lyrics put it: until then the line before it stays current', () => {
    const { at } = views(lrc('[00:01.00]<00:01.00>Morning <00:01.50>light<00:02.00>', '[00:05.00]', '[00:12.00]Evening tide'));
    expect(at(2_000)).toEqual({ line: 0, current: true });
    expect(at(4_999)).toEqual({ line: 0, current: true });
    expect(at(5_000)).toEqual({ line: 1, current: true });
    expect(at(12_000)).toEqual({ line: 2, current: true });
  });

  it('is one row of dots however many marks a pause has', () => {
    const { kinds, at } = views(lrc('[00:01.00]Morning light', '[00:03.00]', '[00:06.00]', '[00:12.00]Evening tide'));
    expect(kinds).toEqual(['Words', 'Dots', 'End', 'Words']);
    expect(at(6_000)).toEqual({ line: 1, current: true });
    expect(at(11_999)).toEqual({ line: 1, current: true });
  });

  it('may come before the first line', () => {
    const { kinds, at } = views(lrc('[00:00.00]', '[00:09.00]Morning light'));
    expect(kinds).toEqual(['Dots', 'Words']);
    expect(at(0)).toEqual({ line: 0, current: true });
    const short = views(lrc('[00:00.00]', '[00:02.00]Morning light'));
    expect(short.kinds).toEqual(['End', 'Words']);
    expect(short.at(0)).toEqual({ line: null, current: false });
  });

  it('is not a line that has only background vocals', () => {
    const { kinds } = views(
      ttml([1, 3, 'Morning light'], [3, 9, '<span ttm:role="x-bg"><span begin="3s" end="4s">ooh</span></span>'], [9, 11, 'Evening tide']),
    );
    expect(kinds).toEqual(['Words', 'Words', 'Words']);
  });
});

describe('after the last line', () => {
  const song = () => ttml([1, 3, 'Morning light'], [4, 6, 'Evening tide']);

  it('it stays current to a near end, and dims before a far or unknown one', () => {
    expect(views(song(), 13_999).look(13_998)).toBe('-+');
    expect(views(song(), 14_000).look(6_000)).toBe('--');
    expect(views(song(), 14_000).at(14_000)).toEqual({ line: 1, current: false });
    expect(views(song()).look(6_000)).toBe('--');
  });

  it('has no dots: nothing more is coming', () => {
    const { kinds, look } = views(lrc('[00:01.00]Morning light', '[00:03.00]'), 60_000);
    expect(kinds).toEqual(['Words', 'End']);
    expect(look(2_999)).toBe('+.');
    expect(look(3_000)).toMatch(/^-/);
  });

  it('a last line without an end is sung to the end of the song', () => {
    expect(views(lrc('[00:01.00]Morning light', '[00:03.00]Evening tide'), 60_000).look(59_999)).toBe('-+');
  });
});

describe('two voices at once', () => {
  it('goes back to the longer line, the shorter one sung, and holds the one sung last', () => {
    const { look, bar } = views(ttml([1, 9, 'Morning light, morning light'], [3, 5, 'and evening'], [12, 14, 'Night']));
    expect(look(2_000)).toBe('+..');
    expect(look(4_000)).toBe('-+.');
    // The second voice is over: it does not turn bright again.
    expect(look(6_000)).toBe('+-.');
    expect(look(9_500)).toBe('+-.');
    expect(bar(9_500)).toMatchObject({ line: 0, next: 2, current: true });
    expect(look(12_000)).toBe('--+');
  });
});

describe('the places', () => {
  const songs = () => [
    lrc('[00:00.00]', '[00:09.00]One', '[00:10.00]', '[00:11.00]Two', '[00:20.00]', '[00:31.00]Three', '[00:33.00]'),
    ttml([1, 9, 'One'], [3, 5, 'two'], [12, 14, 'Three'], [30, 31, 'Four']),
    lrc('[00:01.00]<00:01.00>one <00:01.50>two <00:02.00>', '[00:04.00]<00:04.00>three <00:04.40>four <00:05.00>', '[00:20.00]five six'),
  ];

  it('change only where the timeline does, so a view that wakes there misses none', () => {
    for (const lyrics of songs()) {
      const { timeline } = views(lyrics, 60_000);
      const { place_starts: starts, place_lines, place_current } = timeline;
      expect(starts).toEqual([...starts].sort((a, b) => a - b));
      expect(place_lines).toHaveLength(starts.length);
      expect(place_current).toHaveLength(starts.length);
      for (const start of starts) if (start > 0) expect(nextChange(timeline, start - 1), `${start}`).toBe(start);
    }
  });

  it('are none for lyrics without times', () => {
    const { timeline, at } = views(read('One\n\nTwo\n', 'Song.txt'), 60_000);
    expect(timeline.place_starts).toEqual([]);
    expect(at(10_000)).toEqual({ line: null, current: false });
  });
});

describe('the one-line views', () => {
  it('show the line the lyrics stay at, as the pane does', () => {
    const { at, bar, kinds } = views(
      lrc(
        '[00:01.00]<00:01.00>one <00:01.50>two <00:02.00>',
        '[00:04.00]<00:04.00>three <00:04.40>four <00:05.00>',
        '[00:08.00]five six',
        '[00:09.00]',
        '[00:20.00]seven',
      ),
      60_000,
    );
    for (let t = 0; t <= 30_000; t += 125) {
      const now = at(t);
      expect(bar(t), `${t}`).toMatchObject({ line: now.line, current: now.current, dots: now.line !== null && kinds[now.line] === 'Dots' });
    }
  });

  it('keep the line, all of it sung, through the lyrics’ mark for its end', () => {
    const { bar } = views(lrc('[00:01.00]<00:01.00>one <00:01.50>two', '[00:02.00]', '[00:04.00]three'));
    expect(bar(1_750)).toMatchObject({ line: 0, words: [1, 0.5], next: 2, current: true });
    expect(bar(3_000)).toEqual({ line: 0, next: 2, words: [1, 1], lineProgress: 1, current: true, dots: false });
    expect(bar(4_000)).toMatchObject({ line: 2, next: null, current: true });
  });

  it('show an instrumental’s dots with the next line, and a dimmed line in a long pause', () => {
    const marked = views(lrc('[00:01.00]One', '[00:03.00]', '[00:12.00]Two'));
    expect(marked.bar(500)).toMatchObject({ line: null, next: 0, current: false });
    expect(marked.bar(5_000)).toMatchObject({ line: 1, next: 2, current: true, dots: true });
    const long = views(ttml([1, 3, 'One'], [20, 22, 'Two']));
    expect(long.bar(5_000)).toMatchObject({ line: 0, next: 1, current: false, dots: false });
  });

  it('answer for an empty timeline', () => {
    const none: LyricTimeline = {
      line_starts: [],
      line_ends: [],
      segment_starts: [],
      segment_lines: [],
      word_offsets: [],
      word_starts: [],
      word_ends: [],
      word_held: [],
      line_kinds: [],
      place_starts: [],
      place_lines: [],
      place_current: [],
    };
    expect(lyricsBar(none, 1_000)).toEqual({
      line: null,
      next: null,
      words: [],
      lineProgress: 0,
      current: false,
      dots: false,
    });
  });
});
