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
