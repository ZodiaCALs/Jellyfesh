#!/usr/bin/env node
// Writes the invented sample library that CI's screenshots show (docs/testing.md, "Screenshots"):
// the web mock servers' two albums and four more, as tagged WAV files (RIFF INFO tags and the cover
// in an ID3 chunk, which the core reads) with their gradient covers, and synced lyrics as .lrc files
// beside the songs that have some. Every name, lyric line and picture is made up for the tests, and
// the audio is a sine tone: nothing here is a recording or a real cover.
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
    const audio = taggedWav(a === 0 ? FIRST_SECONDS : SECONDS, track.frequency, {
      title: track.title,
      artist,
      album: album.title,
      track: index + 1,
      year: album.year,
      cover,
    });
    writeFileSync(join(folder, `${base}.wav`), audio);
    const lines = LYRICS[track.id];
    if (lines) {
      const lrc = lines.map(([ms, text]) => `[${stamp(ms)}]${text}`).join('\n');
      writeFileSync(join(folder, `${base}.lrc`), `${lrc}\n`);
    }
    count += 1;
  });
}
console.log(`wrote ${count} songs in ${albums.length} albums to ${out}`);
