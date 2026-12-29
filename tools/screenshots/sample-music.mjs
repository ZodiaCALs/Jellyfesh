#!/usr/bin/env node
// Writes the invented sample library that CI's screenshots show (docs/testing.md, "Screenshots"):
// the web mock servers' two albums and four more, as tagged WAV files (RIFF INFO tags and the cover
// in an ID3 chunk, which the core reads) with their gradient covers, and synced lyrics as .lrc files
// beside the songs that have some. One song, "The Long Way Round", has everything lyrics can have, in a
// .ttml file: the pictures of the lyrics are taken in it. Every name, lyric line and picture is made up
// for the tests, and the audio is a sine tone: nothing here is a recording or a real cover.
//
//   node tools/screenshots/sample-music.mjs <folder>

import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { ALBUMS, ARTISTS, LYRICS } from '../../platforms/web/tests/mock/library.mjs';
import { png, taggedWav } from '../../platforms/web/tests/mock/media.mjs';

/** The first album plays during the screenshots: long enough that they stay on its first songs. */
const FIRST_SECONDS = 60;
/** The others only need to be in the library. */
const SECONDS = 12;

/** The four further albums the macOS screenshots show too (platforms/macos/Tests/ScreenshotTests.swift). */
const MORE = [
  { title: 'Harbour Lights', artist: '1', year: 2023, cover: { from: [120, 190, 140], to: [24, 70, 80] }, tracks: ['Every Rope and Mast', 'Low Water'] },
  { title: 'Weathervane', artist: '2', year: 2022, cover: { from: [230, 200, 120], to: [150, 70, 60] }, tracks: ['North Quay', 'Gull Circles'] },
  { title: 'Blue Hours', artist: '1', year: 2021, cover: { from: [110, 140, 230], to: [40, 30, 110] }, tracks: ['Sounding', 'Abyssal Plain'] },
  { title: 'Cedar and Salt', artist: '2', year: 2020, cover: { from: [200, 120, 170], to: [60, 40, 90] }, tracks: ['Paper Boats', 'Lighthouse Keeper'] },
];

/**
 * The song for the lyrics' pictures: word timing, a line that wraps, translations, a duet's second
 * voice and a background one, a short pause, an instrumental the lyrics mark (dots), right-to-left
 * text, a line without spaces whose words join, with its romanization, and a long pause that nothing
 * marks. `|` stands between words that join; the times are ms.
 */
const LONG_WAY = {
  title: 'The Long Way Round',
  seconds: 75,
  frequency: 293.66,
  lines: [
    { from: 1000, to: 6000, text: 'Down where the evening gathers every lantern by the water', translation: '傍晚把每一盏灯都收拢到水边' },
    { from: 6400, to: 9400, text: 'And you were waiting there', voice: 'v2', background: '(waiting there)', translation: '而你正在那里等着' },
    { from: 12000, to: 16000, text: 'Hold the light a little longer', translation: '把灯再举高一会儿' },
    { from: 17000, to: 26000, text: '' },
    { from: 26000, to: 30000, text: 'نمشي ببطء فوق الماء', translation: '我们在水面上慢慢地走' },
    { from: 30500, to: 35000, text: '灯り|が|水|に|ゆれて|いる', translation: '灯火在水中摇曳', romanization: 'akari ga mizu ni yurete iru' },
    { from: 36000, to: 40000, text: 'We took the long way round', translation: '我们绕了远路' },
    { from: 52000, to: 56000, text: 'And the harbour let us go', translation: '海港就这样放我们走了' },
    { from: 56500, to: 61000, text: 'Lantern after lantern after lantern', translation: '一盏灯接着一盏灯' },
  ],
};

/** The words of a line in its time, each for as long as it is written; a space stands where words do not join. */
function spans(text, from, to) {
  const words = text.split(/ |\|/);
  const joins = [...text].filter((c) => c === ' ' || c === '|').map((c) => (c === '|' ? '' : ' '));
  const length = words.reduce((sum, word) => sum + [...word].length, 0);
  let at = from;
  return words
    .map((word, i) => {
      const begin = at;
      at += ((to - from) * [...word].length) / length;
      return `<span begin="${(begin / 1000).toFixed(3)}" end="${(at / 1000).toFixed(3)}">${word}</span>${joins[i] ?? ''}`;
    })
    .join('');
}

/** The song's lyrics as TTML (docs/lyrics-model.md, "Formats"). */
function ttml(song) {
  const lines = song.lines.map((line) => {
    // The background voice comes in the last third of its line.
    const sung = line.background ? line.from + ((line.to - line.from) * 2) / 3 : line.to;
    const parts = line.text ? [spans(line.text, line.from, sung)] : [];
    if (line.background) parts.push(`<span ttm:role="x-bg">${spans(line.background, sung, line.to)}</span>`);
    if (line.translation) parts.push(`<span ttm:role="x-translation" xml:lang="zh-Hans">${line.translation}</span>`);
    if (line.romanization) parts.push(`<span ttm:role="x-roman" xml:lang="ja-Latn">${line.romanization}</span>`);
    return `      <p begin="${(line.from / 1000).toFixed(3)}" end="${(line.to / 1000).toFixed(3)}" ttm:agent="${line.voice ?? 'v1'}">${parts.join('')}</p>`;
  });
  return `<tt xmlns="http://www.w3.org/ns/ttml" xmlns:itunes="http://music.apple.com/lyric-ttml-internal" xmlns:ttm="http://www.w3.org/ns/ttml#metadata" itunes:timing="Word">
  <head>
    <metadata>
      <ttm:agent type="person" xml:id="v1"/>
      <ttm:agent type="person" xml:id="v2"/>
    </metadata>
  </head>
  <body>
    <div>
${lines.join('\n')}
    </div>
  </body>
</tt>
`;
}

/** `mm:ss.xx` for an LRC time stamp. */
function stamp(ms) {
  const minutes = Math.floor(ms / 60000);
  const seconds = (ms % 60000) / 1000;
  return `${String(minutes).padStart(2, '0')}:${seconds.toFixed(2).padStart(5, '0')}`;
}

/** Folder and file names without the characters Windows refuses. */
function safe(name) {
  return name.replace(/[<>:"/\\|?*]/g, '_');
}

const out = process.argv[2];
if (!out) {
  console.error('usage: node tools/screenshots/sample-music.mjs <folder>');
  process.exit(2);
}

const albums = [
  ...ALBUMS.map((album) => ({ ...album, tracks: album.tracks.map((t) => ({ ...t })) })),
  ...MORE.map((album, a) => ({
    ...album,
    tracks: album.tracks.map((title, i) => ({ id: `m${a}-${i}`, title, frequency: 330 + 55 * (a + i) })),
  })),
  { title: 'Word for Word', artist: '1', year: 2026, cover: { from: [240, 176, 88], to: [88, 40, 72] }, tracks: [{ id: 'long-way', ...LONG_WAY }] },
];

let count = 0;
for (const [a, album] of albums.entries()) {
  const artist = ARTISTS.find((a) => a.id === album.artist)?.name ?? 'Unknown Artist';
  const folder = join(out, safe(artist), safe(album.title));
  mkdirSync(folder, { recursive: true });
  const cover = png(512, album.cover.from, album.cover.to);
  writeFileSync(join(folder, 'cover.png'), cover);
  album.tracks.forEach((track, index) => {
    const base = `${String(index + 1).padStart(2, '0')} ${safe(track.title)}`;
    const audio = taggedWav(track.seconds ?? (a === 0 ? FIRST_SECONDS : SECONDS), track.frequency, {
      title: track.title,
      artist,
      album: album.title,
      track: index + 1,
      year: album.year,
      cover,
    });
    writeFileSync(join(folder, `${base}.wav`), audio);
    if (track.lines) {
      writeFileSync(join(folder, `${base}.ttml`), ttml(track));
    }
    const lines = LYRICS[track.id];
    if (lines) {
      const lrc = lines.map(([ms, text]) => `[${stamp(ms)}]${text}`).join('\n');
      writeFileSync(join(folder, `${base}.lrc`), `${lrc}\n`);
    }
    count += 1;
  });
}
console.log(`wrote ${count} songs in ${albums.length} albums to ${out}`);
