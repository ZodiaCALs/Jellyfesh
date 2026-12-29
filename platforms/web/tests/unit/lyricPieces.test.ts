// A lyric line's pieces (src/lib/drawing/lyricPieces.ts): joined, they are the line's text, for
// every line of jf-lyrics' own golden documents (core/jf-lyrics/tests/golden), so a line has the
// same letters whether it is being sung or not.

import { readdirSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import type { LyricDoc, Word } from '../../src/lib/core/types';
import { isTall, lyricPieces } from '../../src/lib/drawing/lyricPieces';

const golden = fileURLToPath(new URL('../../../../core/jf-lyrics/tests/golden/', import.meta.url));

function word(text: string, joins_next = false): Word {
  return { start_ms: 0, end_ms: 0, text, joins_next };
}

const joined = (line: Parameters<typeof lyricPieces>[0]) =>
  lyricPieces(line)
    .map((piece) => piece.text)
    .join('');

describe('a line’s pieces', () => {
  it('join to its text and hold its words in order, in every golden document', () => {
    let timed = 0;
    for (const format of ['lrc', 'ttml', 'vtt', 'plain']) {
      for (const file of readdirSync(`${golden}${format}`).filter((name) => name.endsWith('.json'))) {
        const doc = JSON.parse(readFileSync(`${golden}${format}/${file}`, 'utf8')) as LyricDoc;
        for (const line of doc.lines ?? []) {
          const where = `${format}/${file}, line ${line.id}`;
          expect(joined(line), where).toBe(line.text);
          const words = lyricPieces(line).filter((piece) => piece.timed);
          expect(words.map((piece) => piece.word), where).toEqual(line.words.map((_, i) => i));
          expect(words.map((piece) => piece.text), where).toEqual(line.words.map((w) => w.text));
          timed += line.words.length;
        }
      }
    }
    expect(timed).toBeGreaterThan(50);
  });

  it('keep the text that has no time, with the word before it', () => {
    const line = { text: '(ooh), yeah !', words: [word('yeah')] };
    expect(lyricPieces(line)).toEqual([
      { text: '(ooh), ', word: -1, timed: false },
      { text: 'yeah', word: 0, timed: true },
      { text: ' !', word: 0, timed: false },
    ]);
  });

  it('join syllables and Han without a space between them', () => {
    expect(lyricPieces({ text: 'wonderful night', words: [word('won', true), word('der', true), word('ful'), word('night')] })).toEqual([
      { text: 'won', word: 0, timed: true },
      { text: 'der', word: 1, timed: true },
      { text: 'ful', word: 2, timed: true },
      { text: ' ', word: 2, timed: false },
      { text: 'night', word: 3, timed: true },
    ]);
    expect(joined({ text: '海の灯', words: [word('海の', true), word('灯')] })).toBe('海の灯');
  });

  it('find a word at the start of a word, not inside another', () => {
    // "at" without a time of its own is in "that" too; the timed one stands alone.
    expect(lyricPieces({ text: 'that at', words: [word('at')] })).toEqual([
      { text: 'that ', word: -1, timed: false },
      { text: 'at', word: 0, timed: true },
    ]);
    expect(lyricPieces({ text: 'la la la', words: [word('la'), word('la'), word('la')] }).map((p) => p.word)).toEqual([0, 0, 1, 1, 2]);
  });

  it('are the line whole without word times, and nothing for a line without text', () => {
    expect(lyricPieces({ text: 'five six', words: [] })).toEqual([{ text: 'five six', word: -1, timed: false }]);
    expect(lyricPieces({ text: '', words: [] })).toEqual([]);
  });

  it('are the words alone when the text does not have them', () => {
    expect(joined({ text: 'something else', words: [word('one'), word('two', true), word('three')] })).toBe('one twothree');
  });
});

describe('the taller line height', () => {
  it('is for Chinese, Japanese and Korean, by the language or by the characters', () => {
    expect(isTall('Morning light', 'ja')).toBe(true);
    expect(isTall('Morning light', 'zh-Hans')).toBe(true);
    expect(isTall('海の灯', null)).toBe(true);
    expect(isTall('바다의 빛', 'en')).toBe(true);
    expect(isTall('𠮷野', null)).toBe(true);
    expect(isTall('Morning light', 'en')).toBe(false);
    expect(isTall('ضوء الصباح', 'ar')).toBe(false);
    // A language whose tag only starts alike ("kok", Konkani) is not one of them.
    expect(isTall('Morning light', 'kok')).toBe(false);
    expect(isTall('', null)).toBe(false);
  });
});
