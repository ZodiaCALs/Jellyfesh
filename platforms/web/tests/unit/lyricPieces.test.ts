// A lyric line's pieces (src/lib/drawing/lyricPieces.ts): joined, they are the line's text, for
// every line of jf-lyrics' own golden documents (core/jf-lyrics/tests/golden), so a line has the
// same letters whether it is being sung or not.

import { readdirSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import type { LyricDoc, Word } from '../../src/lib/core/types';
import { isTall, letters, type LyricAtom, lyricPieces, lyricUnits, standApart } from '../../src/lib/drawing/lyricPieces';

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

describe('a line’s units', () => {
  const textOf = (atom: LyricAtom) => atom.parts.map((part) => part.text).join('');
  /** Each unit as it reads: its boxes with a bar between them, spaces as they are. */
  const units = (line: Parameters<typeof lyricPieces>[0]) =>
    lyricUnits(lyricPieces(line)).map((unit) => ('space' in unit ? unit.space : unit.atoms.map(textOf).join('|')));

  it('join to its text and hold its words in order, in every golden document', () => {
    for (const format of ['lrc', 'ttml', 'vtt', 'plain']) {
      for (const file of readdirSync(`${golden}${format}`).filter((name) => name.endsWith('.json'))) {
        const doc = JSON.parse(readFileSync(`${golden}${format}/${file}`, 'utf8')) as LyricDoc;
        for (const line of doc.lines ?? []) {
          const found = lyricUnits(lyricPieces(line));
          const where = `${format}/${file}, line ${line.id}`;
          expect(found.map((unit) => ('space' in unit ? unit.space : unit.atoms.map(textOf).join(''))).join(''), where).toBe(line.text);
          const timed = found.flatMap((unit) => ('space' in unit ? [] : unit.atoms.flatMap((atom) => atom.parts.filter((part) => part.timed).map((part) => part.word))));
          expect(timed, where).toEqual(line.words.map((_, i) => i));
        }
      }
    }
  });

  it('keep what touches a word with it, so that it moves with it', () => {
    const line = { text: 'Well, (oh) yeah !', words: [word('Well'), word('yeah')] };
    expect(units(line)).toEqual(['Well,', ' ', '(oh)', ' ', 'yeah', ' ', '!']);
    // A word that holds its marks is one with them, as the parsers write it.
    expect(units({ text: '“yeah!” she said', words: [word('“yeah!”'), word('she'), word('said')] })).toEqual(['“yeah!”', ' ', 'she', ' ', 'said']);
    const [first, , untimed] = lyricUnits(lyricPieces(line));
    expect('atoms' in first && first.atoms[0].parts.map(({ text, timed }) => [text, timed])).toEqual([
      ['Well', true],
      [',', false],
    ]);
    // Text that touches no word goes with the one before it.
    expect('atoms' in untimed && untimed.atoms[0].word).toBe(0);
  });

  it('never part syllables of one word, and let Han and kana break where a row may', () => {
    expect(units({ text: 'wonderful night', words: [word('won', true), word('der', true), word('ful'), word('night')] })).toEqual([
      'won|der|ful',
      ' ',
      'night',
    ]);
    expect(units({ text: '夜の海へ', words: [word('夜', true), word('の', true), word('海', true), word('へ')] })).toEqual(['夜', 'の', '海', 'へ']);
    // No row starts with a closing mark or a small kana, and none ends with an opening one.
    expect(units({ text: '夜、ずっと「海」', words: [word('夜', true), word('、', true), word('ず', true), word('っ', true), word('と', true), word('「', true), word('海', true), word('」')] })).toEqual([
      '夜|、',
      'ず|っ',
      'と',
      '「|海|」',
    ]);
    expect(units({ text: '사랑해요 너를', words: [word('사', true), word('랑', true), word('해요'), word('너를')] })).toEqual(['사', '랑', '해요', ' ', '너를']);
  });
});

describe('the letters of a word', () => {
  it('are the ones people see', () => {
    expect(letters('Été')).toEqual(['É', 't', 'é']);
    expect(letters('e\u0301a')).toEqual(['e\u0301', 'a']);
    expect(letters('海の灯')).toEqual(['海', 'の', '灯']);
    expect(letters('사랑')).toEqual(['사', '랑']);
  });

  it('stand apart only where the script does not join them', () => {
    for (const text of ['love', 'Señor', 'любовь', '海の灯', '사랑해', '100%']) expect(standApart(text), text).toBe(true);
    for (const text of ['حبيبي', 'प्यार', 'รัก']) expect(standApart(text), text).toBe(false);
  });
});
