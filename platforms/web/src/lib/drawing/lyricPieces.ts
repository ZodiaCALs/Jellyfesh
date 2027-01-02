// A lyric line in pieces: its timed words and the text between them, in order. The views draw a
// word-timed line from these whether it is being sung or not, so its text is the same letters in
// the same places all the time, and only the words' colours change while they are sung.
//
// A line's words are not all of its text: text without a time of its own ("(ooh), yeah !" may time
// only "yeah") is in `Line.text` and in no word, so words alone would drop it. It lights up once
// the word before it is over, and with the line when it comes first.

export interface LyricPiece {
  text: string;
  /** The word's index in `Line.words`; for the text between words, the word before it (-1: none). */
  word: number;
  /** Whether this is the word itself, not text after it. */
  timed: boolean;
}

interface TimedLine {
  text: string;
  words: readonly { text: string; joins_next: boolean }[];
}

/**
 * The pieces of `line`: joined, they are its text. When its words cannot be found in its text (no
 * parser writes that), the pieces are the words with a space where they do not join.
 */
export function lyricPieces(line: TimedLine): LyricPiece[] {
  const { text, words } = line;
  const pieces: LyricPiece[] = [];
  let at = 0;
  for (let w = 0; w < words.length; w += 1) {
    const joined = w > 0 && words[w - 1].joins_next;
    const from = joined ? (text.startsWith(words[w].text, at) ? at : -1) : findWord(text, words[w].text, at);
    if (from < 0) return joinedWords(words);
    if (from > at) pieces.push({ text: text.slice(at, from), word: w - 1, timed: false });
    pieces.push({ text: words[w].text, word: w, timed: true });
    at = from + words[w].text.length;
  }
  if (at < text.length) pieces.push({ text: text.slice(at), word: words.length - 1, timed: false });
  return pieces;
}

/** Where `word` starts in `text` from `at` on, at the start of the text or after a space. */
function findWord(text: string, word: string, at: number): number {
  let from = text.indexOf(word, at);
  while (from > 0 && text[from - 1] !== ' ') from = text.indexOf(word, from + 1);
  return from;
}

function joinedWords(words: TimedLine['words']): LyricPiece[] {
  const pieces: LyricPiece[] = [];
  words.forEach((word, w) => {
    pieces.push({ text: word.text, word: w, timed: true });
    if (!word.joins_next && w < words.length - 1) pieces.push({ text: ' ', word: w, timed: false });
  });
  return pieces;
}

/** What rises as one: a word with the text that touches it ("(ooh)," and the comma after it), which has no time
 *  of its own. */
export interface LyricAtom {
  parts: LyricPiece[];
  /** The word it goes up with: its own, or for text that touches none, the one before it. */
  word: number;
}

/** What a line is made of: the spaces between, and what stays together in one row, as the plain text would. */
export type LyricUnit = { space: string } | { atoms: LyricAtom[] };

/** Characters no row starts with (closing marks, small kana, the long-vowel sign), and none ends with. */
const CLOSES = /^[\p{Pe}\p{Pf}\u3001\u3002\uff0c\uff0e\uff01\uff1f\uff1a\uff1b!?,.:;%\u2026\u30fb\u30fc\u3041\u3043\u3045\u3047\u3049\u3063\u3083\u3085\u3087\u308e\u30a1\u30a3\u30a5\u30a7\u30a9\u30c3\u30e3\u30e5\u30e7\u30ee\u3005\u303b]/u;
const OPENS = /[\p{Ps}\p{Pi}]$/u;
/** Scripts whose rows may break between any two letters: Chinese, Japanese and Korean, and those that write no
 *  spaces. */
const ANYWHERE = /[\u0e00-\u0eff\u1000-\u109f\u1780-\u17ff\u3040-\u30ff\u3400-\u4dbf\u4e00-\u9fff\uac00-\ud7af\uf900-\ufaff\uff00-\uffef\u{20000}-\u{3134f}]/u;

/** Whether a row may end after `before` and the next one start with `after`, which touch. */
function mayBreak(before: string, after: string): boolean {
  if (CLOSES.test(after) || OPENS.test(before)) return false;
  return ANYWHERE.test([...before].at(-1) ?? '') || ANYWHERE.test([...after][0] ?? '');
}

/**
 * The units of a line's pieces, which its views draw one by one. A word that moves is a box of its own, and a row
 * may break beside a box where it may not inside a word; so what touches and may not be parted is one unit.
 */
export function lyricUnits(pieces: LyricPiece[]): LyricUnit[] {
  const units: LyricUnit[] = [];
  /** Text that touches the word after it ("(" before "ooh"). */
  let before: LyricPiece[] = [];
  const textOf = (atom: LyricAtom) => atom.parts.map((part) => part.text).join('');
  const add = (atom: LyricAtom) => {
    const last = units.at(-1);
    const joined = last && 'atoms' in last && !mayBreak(textOf(last.atoms.at(-1)!), textOf(atom));
    if (joined) last.atoms.push(atom);
    else units.push({ atoms: [atom] });
  };
  const flush = () => {
    if (before.length > 0) add({ parts: before, word: before[0].word });
    before = [];
  };
  for (const piece of pieces) {
    if (piece.timed) {
      add({ parts: [...before, piece], word: piece.word });
      before = [];
      continue;
    }
    for (const text of piece.text.split(/(\s+)/)) {
      if (text === '') continue;
      if (/^\s/.test(text)) {
        flush();
        units.push({ space: text });
        continue;
      }
      // What touches the word before it goes with that one, unless it opens what comes next.
      const last = units.at(-1);
      const part = { text, word: piece.word, timed: false };
      if (before.length === 0 && last && 'atoms' in last && !/^[\p{Ps}\p{Pi}]/u.test(text)) last.atoms.at(-1)!.parts.push(part);
      else before.push(part);
    }
  }
  flush();
  return units;
}

/** The letters of a word as one sees them (a letter with its marks is one). */
export function letters(word: string): string[] {
  if (typeof Intl.Segmenter === 'function') return [...new Intl.Segmenter(undefined, { granularity: 'grapheme' }).segment(word)].map(({ segment }) => segment);
  return [...word];
}

/** Letters that keep their shape when they stand apart: not those of a script that joins them. */
const APART = /^[\p{Script=Latin}\p{Script=Greek}\p{Script=Cyrillic}\p{Script=Armenian}\p{Script=Georgian}\p{Script=Han}\p{Script=Hiragana}\p{Script=Katakana}\p{Script=Hangul}\p{Script=Common}\p{Script=Inherited}]+$/u;

/** Whether a word can be drawn letter by letter. */
export function standApart(word: string): boolean {
  return APART.test(word);
}

/** Hiragana, Katakana, Han (with the ideographs outside the first plane) and Hangul. */
const TALL = /[\u3040-\u30ff\u3400-\u4dbf\u4e00-\u9fff\uac00-\ud7af\uf900-\ufaff\u{20000}-\u{3134f}]/u;

/**
 * Whether a line is set with the taller line height of Chinese, Japanese and Korean text, by the
 * lyrics' language or by its own characters (as the Mac's LyricsLayout.isCJK), never by the
 * language of the page around it.
 */
export function isTall(text: string, language: string | null): boolean {
  return /^(zh|ja|ko|yue)\b/i.test(language ?? '') || TALL.test(text);
}
