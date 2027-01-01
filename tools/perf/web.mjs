// What Jellyfesh Web costs: what its first load downloads, and with a library of 50 000 songs its start,
// each place's first and second visit, scrolling, searching, playing, Now Playing with word-timed
// lyrics, resting, and memory.
//
//     node tools/perf/web.mjs [platforms/web/dist] [--only start,places] [--fluid] [--vinyl]
//
// Serves the built app itself (`npm run build` in platforms/web) and opens it in the Chromium of
// Playwright, or JF_CHROMIUM. The library is invented and written straight into the browser's store, as
// a scan leaves it; its songs are all one minute of silence. Fluid and Vinyl need the end-to-end tests'
// build (docs/web.md): the test code turns Pro on.
//
// Times are processor time in ms, from the renderer's own threads: `main` is the page's thread, `all`
// every thread of the page, `gpu` the process that puts the layers together (in software here, so far
// more than on a real screen's hardware). `script` and `layout` are the parts of `main` the browser
// counts for them; `long` is how many tasks took over 50 ms on the clock, and the longest. While something
// scrolls, `late` is how many of its frames came more than half a frame late, of how many, and the longest wait for
// one (ms on the clock). Compare two builds run one after the other on the same machine, with nothing else running. A
// whole run takes about two minutes, on Linux.

import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { createServer } from 'node:http';
import { createRequire } from 'node:module';
import { dirname, extname, join, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { gzipSync } from 'node:zlib';

const web = resolve(dirname(fileURLToPath(import.meta.url)), '../../platforms/web');
const { chromium } = createRequire(join(web, 'package.json'))('@playwright/test');

const options = process.argv.slice(2);
const taken = new Set();
const flag = (name) => options.includes(name);
const value = (name, fallback) => {
  const at = options.indexOf(name);
  if (at < 0) return fallback;
  taken.add(at + 1);
  return options[at + 1];
};
const ALL = 'downloads,start,places,scroll,search,play,lyrics,rest';
const wanted = new Set(value('--only', ALL).split(','));
const SONGS = Number(value('--songs', '50000'));
const dist = resolve(options.find((option, at) => !option.startsWith('--') && !taken.has(at)) ?? join(web, 'dist'));
if (!existsSync(join(dist, 'index.html'))) throw new Error(`no build in ${dist}: npm run build in platforms/web first`);

const TYPES = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript',
  '.css': 'text/css',
  '.wasm': 'application/wasm',
  '.json': 'application/json',
  '.svg': 'image/svg+xml',
  '.png': 'image/png',
  '.webmanifest': 'application/manifest+json',
};

/** What was asked for: the path, and when (ms on the clock). */
const asked = [];

const server = createServer((request, response) => {
  const path = decodeURIComponent(new URL(request.url, 'http://localhost').pathname).slice(1) || 'index.html';
  const file = resolve(dist, path);
  if (!file.startsWith(dist + sep) || !existsSync(file) || !statSync(file).isFile()) {
    response.writeHead(404).end();
    return;
  }
  asked.push({ path: relative(dist, file), at: performance.now() });
  response.writeHead(200, { 'content-type': TYPES[extname(file)] ?? 'application/octet-stream', 'cache-control': 'max-age=600' });
  response.end(readFileSync(file));
});
await new Promise((done) => server.listen(0, '127.0.0.1', done));
const address = `http://localhost:${server.address().port}/?e2e`;

const closing = [() => server.close()];
const browser = await chromium.launch({
  executablePath: process.env.JF_CHROMIUM || undefined,
  args: ['--autoplay-policy=no-user-gesture-required'],
});
closing.push(() => browser.close());
const system = await browser.newBrowserCDPSession();

const wait = (ms) => new Promise((done) => setTimeout(done, ms));

/** The processes of the browser of a type, and the processor time each has spent (s). */
async function processes(type) {
  const { processInfo } = await system.send('SystemInfo.getProcessInfo');
  return processInfo.filter((p) => p.type === type);
}

/** Processor time (ms) of a process's threads so far: its first thread's, and all of them. */
function spent(pid) {
  let main = 0;
  let all = 0;
  for (const task of readdirSync(`/proc/${pid}/task`)) {
    let time = 0;
    try {
      time = Number(readFileSync(`/proc/${pid}/task/${task}/schedstat`, 'utf8').split(' ')[0]) / 1e6;
    } catch {
      continue; // The thread ended meanwhile.
    }
    all += time;
    if (task === String(pid)) main = time;
  }
  return { main, all };
}

/** Resident memory of a process, in MB. */
function resident(pid) {
  return Number(/VmRSS:\s+(\d+)/.exec(readFileSync(`/proc/${pid}/status`, 'utf8'))[1]) / 1024;
}

function heading() {
  console.log(`${''.padEnd(46)}${['main', 'script', 'layout', 'all', 'gpu', 'long', 'longest'].map((h) => h.padStart(9)).join('')}`);
}

/** A page of the app, watched. */
class Watched {
  static async open(context) {
    const watched = new Watched();
    watched.page = await context.newPage();
    watched.page.on('pageerror', (error) => console.log(`[pageerror] ${error.message}`));
    watched.session = await context.newCDPSession(watched.page);
    await watched.session.send('Performance.enable', { timeDomain: 'threadTicks' });
    await watched.page.addInitScript(() => {
      globalThis.longTasks = [];
      new PerformanceObserver((list) => {
        for (const entry of list.getEntries()) globalThis.longTasks.push(entry.duration);
      }).observe({ type: 'longtask', buffered: true });
    });
    return watched;
  }

  /** Finds the page's process, which nothing names: the renderer that works while the page is given
   *  something to do. Returns what it had spent before that. */
  async find() {
    const before = (await processes('renderer')).map((p) => ({ id: p.id, ...spent(p.id) }));
    await this.page.evaluate(() => {
      const until = performance.now() + 60;
      while (performance.now() < until);
    });
    const worked = (process) => spent(process.id).main - process.main;
    const mine = before.reduce((most, process) => (worked(process) > worked(most) ? process : most));
    this.pid = mine.id;
    this.gpu = (await processes('GPU'))[0]?.id;
    return mine;
  }

  async counts() {
    const { metrics } = await this.session.send('Performance.getMetrics');
    const of = (name) => (metrics.find((m) => m.name === name)?.value ?? 0) * 1000;
    return {
      ...spent(this.pid),
      script: of('ScriptDuration'),
      layout: of('LayoutDuration') + of('RecalcStyleDuration'),
      gpu: this.gpu ? spent(this.gpu).all : 0,
      long: await this.page.evaluate(() => globalThis.longTasks.length),
    };
  }

  async say(name, before, more = '') {
    const after = await this.counts();
    const tasks = await this.page.evaluate((from) => globalThis.longTasks.slice(from), before.long);
    const parts = ['main', 'script', 'layout', 'all', 'gpu'].map((part) => (after[part] - before[part]).toFixed(1).padStart(9));
    parts.push(String(tasks.length).padStart(9), Math.max(0, ...tasks).toFixed(0).padStart(9));
    console.log(`${name.padEnd(46)}${parts.join('')}${more}`);
  }

  /** As `step`, for something that scrolls: how its frames came, too. */
  async scrolls(name, action, ms = 500) {
    await this.page.evaluate(() => {
      const frames = (globalThis.frames = { waits: [], on: true });
      let last = performance.now();
      const tick = (now) => {
        frames.waits.push(now - last);
        last = now;
        if (frames.on) requestAnimationFrame(tick);
      };
      requestAnimationFrame(tick);
    });
    const before = await this.counts();
    await action();
    const waits = await this.page.evaluate(() => {
      globalThis.frames.on = false;
      return globalThis.frames.waits.slice(2);
    });
    await wait(ms);
    const late = waits.filter((wait) => wait > 25).length;
    await this.say(name, before, `   ${late} late of ${waits.length}, the longest ${Math.max(...waits).toFixed(0)} ms`);
  }

  /** Does something and says what the page did in the `ms` after it. */
  async step(name, action, ms = 1000) {
    const before = await this.counts();
    await action();
    await wait(ms);
    await this.say(name, before);
  }

  /** The step's action in the page, for one that must not cost the page more than itself. */
  run(action, argument) {
    return this.page.evaluate(action, argument);
  }

  /** Clicks what the selector finds in the page on screen: the driver's own ways to find a button walk
   *  every element of a long list first. */
  click(selector) {
    return this.run((selector) => document.querySelector(`.route ${selector}`).click(), selector);
  }

  go(place) {
    return this.run((place) => globalThis.jellyfesh.nav.switchTab(place), place);
  }

  async memory(when) {
    await this.session.send('HeapProfiler.collectGarbage');
    const { metrics } = await this.session.send('Performance.getMetrics');
    const heap = (metrics.find((m) => m.name === 'JSHeapUsedSize')?.value ?? 0) / 1048576;
    console.log(`${`memory ${when}`.padEnd(46)}${resident(this.pid).toFixed(0).padStart(9)} MB resident, ${heap.toFixed(0)} the script's`);
  }
}

/** Opens the app and waits for Home. */
async function open(watched) {
  await watched.page.goto(address);
  await watched.page.getByRole('heading', { name: 'Home', level: 1 }).waitFor();
}

/** Writes the library, as scans, hearts and plays leave it. */
async function fill(context) {
  const { page } = await Watched.open(context);
  await page.goto(address);
  await page.getByRole('heading', { name: 'Home', level: 1 }).waitFor();
  await page.evaluate(async (songs) => {
    const words = 'Moon Rain Heart Gold Fire Wild Echo Paper Love City Night Silver Zero Alpha Storm Dream Glass Été Señor Ångström 夜曲 晴天 さくら'.split(' ');
    const word = (n) => words[n % words.length];
    // Numbers that jump about, the same ones each time.
    const pick = (seed, of) => (Math.imul(seed ^ 0x9e3779b9, 2654435761) >>> 8) % of;
    const open = indexedDB.open('jellyfesh-library');
    const db = await new Promise((done, fail) => {
      open.onsuccess = () => done(open.result);
      open.onerror = () => fail(open.error);
    });
    const covers = [];
    for (let n = 0; n < 40; n++) {
      const canvas = new OffscreenCanvas(600, 600);
      const paint = canvas.getContext('2d');
      const gradient = paint.createLinearGradient(0, 0, 600, 600);
      gradient.addColorStop(0, `hsl(${n * 9} 70% 45%)`);
      gradient.addColorStop(1, `hsl(${n * 9 + 80} 60% 70%)`);
      paint.fillStyle = gradient;
      paint.fillRect(0, 0, 600, 600);
      covers.push(new Uint8Array(await (await canvas.convertToBlob({ type: 'image/jpeg', quality: 0.9 })).arrayBuffer()));
    }
    const change = db.transaction(['folders', 'tracks', 'artwork'], 'readwrite');
    change.objectStore('folders').put({ id: 1, name: 'Music', addedAt: 1.7e12, lastScan: { at: 1.7e12, added: songs, updated: 0, removed: 0, errors: 0 } });
    covers.forEach((bytes, n) => change.objectStore('artwork').put({ bytes, mime: 'image/jpeg' }, `cover-${n}`));
    const albums = Math.ceil(songs / 8.33);
    const artists = Math.ceil(albums / 3);
    const tracks = change.objectStore('tracks');
    for (let n = 0; n < songs; n++) {
      const album = Math.floor((n * albums) / songs);
      const by = pick(album, artists);
      const artist = `${word(by)} ${word(pick(by, 97))} ${by}`;
      const title = `${word(pick(n, 23))} ${word(pick(n + 7, 19))} ${n}`;
      const guest = n % 9 === 0 ? ` feat. ${word(n)} ${pick(n, artists)}` : '';
      const path = `${artist}/${word(album)} ${album}/${n % 12} ${title}.flac`;
      tracks.put({
        key: `1/${path}`,
        folder: 1,
        path,
        title,
        artist: artist + guest,
        artist_values: [artist + guest],
        explicit_artists: [],
        album: `${word(album)} ${word(pick(album, 21))} ${album}`,
        album_artist: artist,
        year: 1960 + pick(album, 66),
        track_no: (n % 12) + 1,
        disc_no: 1,
        duration_ms: 60_000,
        replaygain: { track_gain_db: -6.5, track_peak: 0.98, album_gain_db: -7.1, album_peak: 1 },
        artwork: `cover-${album % covers.length}`,
        lyrics_path: null,
        size: 24_000_000 + n,
        modified_ms: 1.7e12 + n * 1000,
        added_ms: 1.7e12 + album * 60_000,
        codec: 'FLAC',
        sample_rate: 44_100,
        bitrate_kbps: 900,
        genre: word(pick(album, 11)),
        language: null,
      });
    }
    await new Promise((done, fail) => {
      change.oncomplete = done;
      change.onerror = () => fail(change.error);
    });
    db.close();
  }, SONGS);
  await page.reload();
  await page.getByRole('heading', { name: 'Home', level: 1 }).waitFor();
  await page.evaluate(async () => {
    const { library, collections } = globalThis.jellyfesh;
    const songs = library.songs('title', false, 0, 6000).map((item) => ({ plugin: 'library', item }));
    // One change to the collections for each list, not one for each song.
    collections.update((inner) => {
      const add = (name, list) => inner.add_to_playlist(inner.create_playlist(name, 1.7e12), JSON.stringify(list), undefined, 1.7e12);
      add('Five Thousand', songs.slice(0, 5000));
      for (let n = 0; n < 40; n++) add(`Playlist ${n}`, songs.slice(n * 20, n * 20 + 40));
      for (let n = 0; n < 500; n++) inner.set_favorite(JSON.stringify(songs[n * 11]), true, 1.7e12 + n);
      for (let n = 0; n < 200; n++) inner.record_play(JSON.stringify(songs[n * 7]), 1.7e12 + n * 60_000, true);
    });
    await collections.flush();
  });
  await page.close();
}

/** Gives the library's folder back, as picking it again does: every song is a minute of silence. */
function giveFolder(watched) {
  return watched.run(() => {
    const samples = 60 * 44_100;
    const bytes = new DataView(new ArrayBuffer(44 + samples * 2));
    const text = (at, letters) => [...letters].forEach((letter, n) => bytes.setUint8(at + n, letter.charCodeAt(0)));
    text(0, 'RIFF');
    bytes.setUint32(4, 36 + samples * 2, true);
    text(8, 'WAVEfmt ');
    bytes.setUint32(16, 16, true);
    bytes.setUint16(20, 1, true);
    bytes.setUint16(22, 1, true);
    bytes.setUint32(24, 44_100, true);
    bytes.setUint32(28, 88_200, true);
    bytes.setUint16(32, 2, true);
    bytes.setUint16(34, 16, true);
    text(36, 'data');
    bytes.setUint32(40, samples * 2, true);
    globalThis.silence = new File([bytes.buffer], 'silence.wav', { type: 'audio/wav' });
    globalThis.jellyfesh.library.visit.set(1, { get: () => globalThis.silence });
  });
}

/** Plays the minute of silence with lyrics whose every word is timed, as a dropped file. */
async function playLyrics(watched) {
  await watched.run(async () => {
    const line = 'Down where the evening gathers every lantern by the water'.split(' ');
    const stamp = (ms) => `${String(Math.floor(ms / 60_000)).padStart(2, '0')}:${((ms % 60_000) / 1000).toFixed(2).padStart(5, '0')}`;
    const lines = [];
    for (let start = 500; start < 58_000; start += 4000) {
      const step = 3600 / line.length;
      lines.push(`[${stamp(start)}]${line.map((word, n) => `<${stamp(start + n * step)}>${word}`).join(' ')}`);
    }
    const { files, player } = globalThis.jellyfesh;
    const entries = await files.add([
      new File([globalThis.silence], 'word by word.wav', { type: 'audio/wav' }),
      new File([`${lines.join('\n')}\n`], 'word by word.lrc', { type: 'text/plain' }),
    ]);
    player.playEntries(entries);
  });
  await playing(watched, 'word by word');
}

/** Waits until something plays (the song of this title). */
function playing(watched, title = null) {
  return watched.page.waitForFunction(
    (title) => {
      const { player } = globalThis.jellyfesh;
      return player.playing && player.positionMs > 0 && (title === null || player.current?.title === title);
    },
    title,
    { polling: 100 },
  );
}

const size = (bytes) => (bytes / 1024).toFixed(0).padStart(7);

try {
  if (wanted.has('downloads')) {
    // The first visit ever: nothing kept, no library.
    const context = await browser.newContext({ viewport: { width: 1280, height: 800 } });
    const watched = await Watched.open(context);
    await open(watched);
    const shown = performance.now();
    await wait(3000);
    console.log(`${'the first load, KiB'.padEnd(46)}${'raw'.padStart(7)}${'gzip'.padStart(7)}`);
    for (const [title, part] of [
      ['before Home shows', asked.filter((a) => a.at <= shown)],
      ['in the 3 s after', asked.filter((a) => a.at > shown)],
    ]) {
      const files = [...new Set(part.map((a) => a.path))].map((path) => {
        const bytes = readFileSync(join(dist, path));
        return { path, raw: bytes.length, gzip: gzipSync(bytes, { level: 9 }).length };
      });
      const sum = (key) => files.reduce((all, file) => all + file[key], 0);
      console.log(`${title.padEnd(46)}${size(sum('raw'))}${size(sum('gzip'))}`);
      for (const file of files.sort((a, b) => b.gzip - a.gzip)) console.log(`  ${file.path.padEnd(44)}${size(file.raw)}${size(file.gzip)}`);
    }
    await context.close();
  }

  const context = await browser.newContext({ viewport: { width: 1280, height: 800 } });
  await fill(context);
  heading();
  let watched;
  for (const visit of wanted.has('start') ? ['start, to Home', 'and once more'] : ['start, to Home']) {
    if (watched) await watched.page.close();
    watched = await Watched.open(context);
    const began = performance.now();
    await open(watched);
    const clock = performance.now() - began;
    const { main, all } = await watched.find();
    console.log(`${visit.padEnd(46)}${main.toFixed(1).padStart(9)}${''.padStart(18)}${all.toFixed(1).padStart(9)}   ${clock.toFixed(0)} ms on the clock`);
  }
  await watched.step('the 3 s after', () => {}, 3000);
  await watched.memory('after the start');
  await giveFolder(watched);
  // The tests' handle keeps the aurora still: here it drifts, as it does for people.
  await watched.run(() => delete document.documentElement.dataset.ambient);
  if (flag('--fluid') || flag('--vinyl')) {
    const { startProCodes, TEST_CODE } = await import(join(web, 'tests/mock/procodes.mjs'));
    const codes = await startProCodes({ port: 4650 });
    closing.push(() => codes.close());
    await watched.run((code) => globalThis.jellyfesh.pro.enter(code), TEST_CODE);
    await watched.run(
      ({ fluid, vinyl }) => {
        globalThis.jellyfesh.settings.update((settings) => {
          if (fluid) settings.style = 'fluid';
          settings.vinyl = vinyl;
        });
      },
      { fluid: flag('--fluid'), vinyl: flag('--vinyl') },
    );
    if (!(await watched.run(() => globalThis.jellyfesh.pro.active))) throw new Error('Pro is off: not a build for the end-to-end tests');
  }

  const PLACES = ['home', 'albums', 'artists', 'songs', 'playlists', 'favourites', 'search', 'sources', 'settings'];
  if (wanted.has('places')) {
    for (const visit of ['first', 'second']) {
      for (const place of visit === 'first' ? PLACES.slice(1) : PLACES) await watched.step(`${place}, ${visit} visit`, () => watched.go(place));
    }
    await watched.memory('after a tour');
  }

  if (wanted.has('scroll')) {
    const wheel = async () => {
      for (let notch = 0; notch < 60; notch++) {
        await watched.page.mouse.wheel(0, 120);
        await wait(25);
      }
    };
    /** As far in one go as a hand on the scroll bar takes it, there and back. */
    const drag = () =>
      watched.run(async () => {
        let list = document.querySelector('.route');
        while (list && !/auto|scroll/.test(getComputedStyle(list).overflowY)) list = list.parentElement;
        const most = Math.min(list.scrollHeight - list.clientHeight, 200_000);
        const from = list.scrollTop;
        for (let step = 1; step <= 60; step++) {
          list.scrollTop = from + ((most - from) * step) / 60;
          await new Promise((done) => requestAnimationFrame(done));
        }
      });
    for (const [place, open] of [
      ['songs', () => watched.go('songs')],
      ['albums', () => watched.go('albums')],
      ['artists', () => watched.go('artists')],
      ['favourites', () => watched.go('favourites')],
      [
        'a playlist of 5 000',
        async () => {
          await watched.go('playlists');
          await wait(1000);
          await watched.click('[aria-label="Open Five Thousand"]');
        },
      ],
    ]) {
      await open();
      await wait(1000);
      await watched.page.mouse.move(900, 500);
      await watched.scrolls(`${place}, sixty notches of the wheel`, wheel);
      await watched.scrolls('and sixty more', wheel);
      await watched.scrolls('and on by the scroll bar', drag);
    }
    await watched.go('songs');
    await wait(1000);
    await watched.step(
      'songs, down to the 5 000th',
      () =>
        watched.run(async () => {
          let list = document.querySelector('.route');
          while (list && !/auto|scroll/.test(getComputedStyle(list).overflowY)) list = list.parentElement;
          const until = performance.now() + 20_000;
          while (list.scrollHeight < 5000 * 50 && performance.now() < until) {
            list.scrollTop = list.scrollHeight;
            await new Promise((done) => requestAnimationFrame(done));
          }
          list.scrollTop = 5000 * 50;
        }),
      500,
    );
    await watched.memory('after scrolling');
  }

  if (wanted.has('search')) {
    await watched.go('search');
    await watched.page.getByRole('searchbox').first().click();
    let typed = '';
    for (const letter of 'moon rain') {
      typed += letter;
      await watched.step(`search as one types: “${typed}”`, () => watched.page.keyboard.type(letter), 700);
    }
  }

  if (wanted.has('play')) {
    await watched.go('playlists');
    await wait(1000);
    await watched.step(
      'a playlist of 5 000 opens',
      async () => {
        await watched.click('[aria-label="Open Five Thousand"]');
        await watched.page.waitForFunction(() => document.querySelector('.route h1')?.textContent === 'Five Thousand');
      },
      1000,
    );
    await watched.step(
      'and plays',
      async () => {
        await watched.click('.pill.primary');
        await playing(watched);
      },
      3000,
    );
    await watched.go('home');
    await wait(1000);
    for (const time of ['Next, Home showing', 'and again']) await watched.step(time, () => watched.run(() => globalThis.jellyfesh.player.next()), 2500);
    await watched.step('Now Playing opens', () => watched.run(() => globalThis.jellyfesh.nav.openNowPlaying('queue')), 1500);
    await watched.step('Next, its queue showing', () => watched.run(() => globalThis.jellyfesh.player.next()), 2500);
    await watched.step('10 s playing, its queue showing', () => {}, 10_000);
    await watched.run(() => globalThis.jellyfesh.nav.closeNowPlaying());
    await watched.go('songs');
    await wait(1000);
    await watched.step(
      `all ${SONGS} songs play`,
      async () => {
        await watched.click('.pill.primary');
        await playing(watched);
      },
      3000,
    );
    await watched.step('Next', () => watched.run(() => globalThis.jellyfesh.player.next()), 2500);
    await watched.memory('after playing');
  }

  if (wanted.has('lyrics')) {
    await playLyrics(watched);
    await watched.run(() => globalThis.jellyfesh.nav.openNowPlaying('lyrics'));
    await wait(2000);
    await watched.step('10 s of word-timed lyrics', () => {}, 10_000);
    await watched.run(() => globalThis.jellyfesh.nav.closeNowPlaying());
    await watched.go('home');
    await wait(1500);
    await watched.step('10 s playing, Home showing', () => {}, 10_000);
  }

  if (wanted.has('rest')) {
    await watched.run(() => globalThis.jellyfesh.player.pause());
    await wait(2000);
    await watched.step('10 s paused', () => {}, 10_000);
  }
  await watched.memory('at the end');
} finally {
  for (const close of closing.reverse()) await close();
}
