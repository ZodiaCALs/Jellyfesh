#!/usr/bin/env node
// Renders a promo film: every frame of its scene page in Chromium (Playwright), encoded by ffmpeg.
//
//   node marketing/promo/render.mjs                          the v0.1.1 film, with its music
//   node marketing/promo/render.mjs --scene v0.1.0           the v0.1.0 film
//   node marketing/promo/render.mjs --scene v0.0.7           the v0.0.7 film, as it was made
//   node marketing/promo/render.mjs --fps 30                 another frame rate (default 60)
//   node marketing/promo/render.mjs --from 7 --to 20         a part, no music (build/part.mp4)
//   node marketing/promo/render.mjs --stills 1,12.4,33       PNG stills (build/stills/)
//   --build DIR   where frames and intermediate files go (default marketing/promo/build)
//   --workers N   pages rendering at once (default 3)
//   --resume      after an interrupted render: keeps the frames already there
//
// The page draws the frame for a time t that this script sets (window.renderAt), so the result
// is the same however long a frame takes. The whole film is rendered once to JPEG frames
// (quality 98) and encoded in two passes to a fixed bitrate, so its size is known; the frames
// are deleted afterwards. Each film's music comes from its script in music/. Output (H.264
// High, yuv420p, BT.709, +faststart, AAC 192 kb/s): for v0.1.1 and v0.1.0,
// build/jellyfesh-<film>-promo.mp4 and build/jellyfesh-<film>-poster.jpg; for v0.0.7,
// website/assets/video/jellyfesh-v0.0.7-public-beta.mp4 and .jpg.
import { spawn, spawnSync } from 'node:child_process';
import { createReadStream, existsSync, mkdirSync, promises as fsp, rmSync, statSync } from 'node:fs';
import { createServer } from 'node:http';
import { createRequire } from 'node:module';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(HERE, '../..');
const require = createRequire(import.meta.url);

/** Playwright from this folder's node_modules, PLAYWRIGHT_MODULE, or the global npm modules. */
function playwright() {
  const candidates = ['playwright'];
  if (process.env.PLAYWRIGHT_MODULE) candidates.unshift(process.env.PLAYWRIGHT_MODULE);
  try {
    const globalRoot = spawnSync('npm', ['root', '-g'], { encoding: 'utf8' }).stdout.trim();
    if (globalRoot) candidates.push(path.join(globalRoot, 'playwright'));
  } catch {
    // No npm: only the candidates above.
  }
  for (const candidate of candidates) {
    try {
      return require(candidate);
    } catch {
      // Try the next.
    }
  }
  throw new Error('Playwright is not installed: npm i playwright (and npx playwright install chromium), or set PLAYWRIGHT_MODULE to its folder.');
}

const args = process.argv.slice(2);
const opt = (name, fallback) => {
  const i = args.indexOf(`--${name}`);
  return i >= 0 ? args[i + 1] : fallback;
};
const BUILD = path.resolve(opt('build', path.join(HERE, 'build')));
const VIDEO_DIR = path.join(ROOT, 'website', 'assets', 'video');
// The films: their page, length, music, bitrate and where the video and its poster go.
const FILMS = {
  'v0.1.1': {
    page: 'marketing/promo/scene-v0.1.1/index.html',
    duration: 176,
    music: 'make_music_v0.1.1.py',
    wav: 'music-v0.1.1.wav',
    // 176 s at about 2.5 Mb/s of video and 192 kb/s of music stays under 60 MB.
    kbps: 2480,
    // The picture is mostly soft gradients, which x264 turns into blocks at this bitrate. So its
    // levels are dithered, dark places and colour get more of the bits, block edges are smoothed
    // more, and x264 adds little texture of its own.
    dither: true,
    x264: ['-aq-mode', '3', '-chromaoffset', '-12', '-deblock', '1:1', '-psy-rd', '0.3:0'],
    out: path.join(BUILD, 'jellyfesh-v0.1.1-promo.mp4'),
    poster: path.join(BUILD, 'jellyfesh-v0.1.1-poster.jpg'),
    // The name over the ribbons, with the release under it.
    posterAt: 11.6,
    // The ribbons are WebGL, drawn in software so no graphics card is needed.
    chromium: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'],
  },
  'v0.1.0': {
    page: 'marketing/promo/scene-v0.1.0/index.html',
    duration: 148.8,
    music: 'make_music_v0.1.0.py',
    wav: 'music-v0.1.0.wav',
    // 148.8 s at about 2.85 Mb/s of video and 192 kb/s of music stays under 60 MB.
    kbps: 2850,
    out: path.join(BUILD, 'jellyfesh-v0.1.0-promo.mp4'),
    poster: path.join(BUILD, 'jellyfesh-v0.1.0-poster.jpg'),
    // The lettering, with the release under it.
    posterAt: 5.9,
  },
  'v0.0.7': {
    page: 'marketing/promo/scene/index.html',
    duration: 70,
    music: 'make_music.py',
    wav: 'music.wav',
    // 70 s at about 2.55 Mb/s of video and 192 kb/s of music stays under 25 MB.
    kbps: 2550,
    out: path.join(VIDEO_DIR, 'jellyfesh-v0.0.7-public-beta.mp4'),
    poster: path.join(VIDEO_DIR, 'jellyfesh-v0.0.7-public-beta.jpg'),
    posterAt: 6.3,
  },
};
const FILM_NAME = opt('scene', 'v0.1.1');
const FILM = FILMS[FILM_NAME];
if (!FILM) {
  console.error(`Unknown --scene ${FILM_NAME}: one of ${Object.keys(FILMS).join(', ')}`);
  process.exit(2);
}
const DURATION = FILM.duration;
const FPS = Number(opt('fps', '60'));
const FROM = Number(opt('from', '0'));
const TO = Number(opt('to', String(DURATION)));
const STILLS = opt('stills', null);
const WORKERS = Number(opt('workers', '3'));
// Headless Chromium keeps memory from every frame whose transforms change scale (the camera), so
// each page is replaced after this many frames; a page then stays under about 2 GB.
const RECYCLE = Number(opt('recycle', '120'));
const WHOLE = FROM === 0 && TO === DURATION && !STILLS;
const OUT = path.resolve(opt('out', WHOLE ? FILM.out : path.join(BUILD, 'part.mp4')));
const POSTER = path.resolve(opt('poster', opt('out', null) ? path.join(path.dirname(OUT), `${path.basename(OUT, path.extname(OUT))}-poster.jpg`) : FILM.poster));
const VIDEO_KBPS = Number(opt('kbps', String(FILM.kbps)));

const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.json': 'application/json', '.svg': 'image/svg+xml', '.png': 'image/png', '.jpg': 'image/jpeg', '.woff2': 'font/woff2' };

/** A small static server for the repository (the page also uses website/assets for the brand). */
function serve() {
  return new Promise((resolve) => {
    const server = createServer((req, res) => {
      const url = decodeURIComponent(new URL(req.url, 'http://x').pathname);
      const file = path.join(ROOT, path.normalize(url));
      if (!file.startsWith(ROOT + path.sep) || !existsSync(file) || statSync(file).isDirectory()) {
        res.writeHead(404);
        res.end();
        return;
      }
      res.writeHead(200, { 'content-type': TYPES[path.extname(file)] ?? 'application/octet-stream' });
      createReadStream(file).pipe(res);
    });
    server.listen(0, '127.0.0.1', () => resolve(server));
  });
}

function run(cmd, argv) {
  const r = spawnSync(cmd, argv, { stdio: 'inherit' });
  if (r.status !== 0) throw new Error(`${cmd} ${argv.join(' ')} failed (${r.status})`);
}

async function openPage(browser, url) {
  const context = await browser.newContext({ viewport: { width: 1920, height: 1080 }, deviceScaleFactor: 1 });
  // Closing a page's context ends its renderer and gives back what it held.
  context.setDefaultTimeout(120000);
  const page = await context.newPage();
  page.on('pageerror', (e) => console.error('page error:', e.message));
  page.on('console', (m) => m.type() === 'error' && console.error('console:', m.text()));
  await page.goto(url);
  await page.evaluate(() => window.buildAll());
  return page;
}

// x264: High profile, a keyframe every two seconds, BT.709 tagged; film tuning and a slow preset
// keep gradients and small type clean at this bitrate. A film's own options come last.
const X264 = (fps) => ['-c:v', 'libx264', '-preset', 'slow', '-tune', 'film', '-pix_fmt', 'yuv420p', '-profile:v', 'high', '-level', '4.2', '-g', String(fps * 2), '-colorspace', 'bt709', '-color_primaries', 'bt709', '-color_trc', 'bt709', '-color_range', 'tv', ...(FILM.x264 ?? [])];
/** The filter from frames to BT.709 at video levels: JPEG frames are full-range BT.601 YCbCr, PNG frames RGB. */
function to709(jpeg) {
  const from = jpeg ? 'in_color_matrix=bt601:in_range=full:' : '';
  if (!FILM.dither) return `scale=${from}out_color_matrix=bt709:out_range=tv`;
  // Exact, with the rounding spread over the pixels around it by zimg. An ffmpeg without zimg goes by
  // way of 16 bits instead, where its own scaler dithers with a fixed pattern (a little less smooth).
  const zimg = spawnSync('ffmpeg', ['-hide_banner', '-h', 'filter=zscale'], { encoding: 'utf8' }).stdout.includes('Filter zscale');
  if (zimg) return `zscale=matrixin=${jpeg ? '170m' : 'gbr'}:rangein=full:matrix=709:range=limited:primariesin=709:primaries=709:transferin=709:transfer=709:dither=error_diffusion,format=yuv420p`;
  const exact = 'flags=bicubic+accurate_rnd+full_chroma_int+full_chroma_inp';
  return `scale=${from}${exact},format=gbrp16le,scale=out_color_matrix=bt709:out_range=tv:${exact}`;
}

async function main() {
  mkdirSync(BUILD, { recursive: true });
  const { chromium } = playwright();
  const server = await serve();
  const url = `http://127.0.0.1:${server.address().port}/${FILM.page}`;
  const launch = () => chromium.launch({ args: FILM.chromium ?? [] });
  const browser = await launch();
  const started = Date.now();

  if (STILLS) {
    const page = await openPage(browser, url);
    const dir = path.resolve(opt('dir', path.join(BUILD, 'stills')));
    mkdirSync(dir, { recursive: true });
    for (const t of STILLS.split(',').map(Number)) {
      await page.evaluate((x) => window.renderAt(x), t);
      const file = path.join(dir, `still-${t.toFixed(2).padStart(6, '0')}.png`);
      await page.screenshot({ path: file, type: 'png' });
      console.log(file);
    }
    await browser.close();
    server.close();
    return;
  }

  const frames = Math.round((TO - FROM) * FPS);
  if (!WHOLE) {
    // A part: PNG frames straight into one constant-quality pass.
    let page = await openPage(browser, url);
    const ff = spawn('ffmpeg', ['-y', '-loglevel', 'error', '-f', 'image2pipe', '-framerate', String(FPS), '-c:v', 'png', '-i', '-', ...X264(FPS), '-crf', opt('crf', '18'), '-vf', to709(false), '-movflags', '+faststart', OUT], { stdio: ['pipe', 'inherit', 'inherit'] });
    for (let i = 0; i < frames; i++) {
      if (i > 0 && i % RECYCLE === 0) {
        await page.context().close();
        page = await openPage(browser, url);
      }
      await page.evaluate((x) => window.renderAt(x), FROM + i / FPS);
      const shot = await page.screenshot({ type: 'png' });
      if (!ff.stdin.write(shot)) await new Promise((r) => ff.stdin.once('drain', r));
      if (i % FPS === 0) process.stdout.write(`\rframe ${i}/${frames}   `);
    }
    ff.stdin.end();
    await new Promise((r) => ff.on('close', r));
    await browser.close();
    server.close();
    console.log(`\n${OUT} in ${((Date.now() - started) / 1000).toFixed(0)} s`);
    return;
  }

  // The whole video: frames from several pages at once, kept as JPEG for the two passes. Each page
  // has a browser of its own, because one browser draws all its pages in a single process.
  const frameDir = path.join(BUILD, `frames-${FILM_NAME}`);
  if (!args.includes('--resume')) rmSync(frameDir, { recursive: true, force: true });
  mkdirSync(frameDir, { recursive: true });
  const name = (i) => path.join(frameDir, `f${String(i).padStart(5, '0')}.jpg`);
  const todo = Array.from({ length: frames }, (_, i) => i).filter((i) => !existsSync(name(i)));
  let next = 0;
  let done = 0;
  await Promise.all(
    Array.from({ length: WORKERS }, async (_, w) => {
      const own = w === 0 ? browser : await launch();
      let page = await openPage(own, url);
      let count = 0;
      while (next < todo.length) {
        const i = todo[next++];
        if (count > 0 && count % RECYCLE === 0) {
          await page.context().close();
          page = await openPage(own, url);
        }
        count += 1;
        await page.evaluate((x) => window.renderAt(x), i / FPS);
        const shot = await page.screenshot({ type: 'jpeg', quality: 98 });
        // Under another name first, so a frame that is there is whole.
        await fsp.writeFile(`${name(i)}.part`, shot);
        await fsp.rename(`${name(i)}.part`, name(i));
        done += 1;
        if (done % FPS === 0) {
          const eta = ((Date.now() - started) / done) * (todo.length - done) / 1000;
          process.stdout.write(`\rframes ${frames - todo.length + done}/${frames}  eta ${eta.toFixed(0)} s   `);
        }
      }
      await own.close();
    }),
  );
  server.close();
  process.stdout.write(`\nrendered in ${((Date.now() - started) / 1000).toFixed(0)} s\n`);
  // The poster, from the rendered frame rather than the compressed film.
  mkdirSync(path.dirname(POSTER), { recursive: true });
  const poster = Math.min(frames - 1, Math.round(Number(opt('poster-at', String(FILM.posterAt))) * FPS));
  run('ffmpeg', ['-y', '-loglevel', 'error', '-i', name(poster), '-frames:v', '1', '-q:v', '2', POSTER]);

  const silent = path.join(BUILD, 'video.mp4');
  const log = path.join(BUILD, 'x264-2pass');
  const input = ['-framerate', String(FPS), '-i', path.join(frameDir, 'f%05d.jpg')];
  const rate = ['-b:v', `${VIDEO_KBPS}k`, '-maxrate', `${Math.round(VIDEO_KBPS * 2.4)}k`, '-bufsize', `${VIDEO_KBPS * 4}k`, '-passlogfile', log];
  run('ffmpeg', ['-y', '-loglevel', 'error', ...input, ...X264(FPS), ...rate, '-pass', '1', '-vf', to709(true), '-an', '-f', 'mp4', '/dev/null']);
  run('ffmpeg', ['-y', '-loglevel', 'error', ...input, ...X264(FPS), ...rate, '-pass', '2', '-vf', to709(true), '-movflags', '+faststart', silent]);
  if (!args.includes('--keep-frames')) rmSync(frameDir, { recursive: true, force: true });

  // The music, then the two together.
  const wav = path.join(BUILD, FILM.wav);
  if (!existsSync(wav)) run('python3', [path.join(HERE, 'music', FILM.music), wav]);
  mkdirSync(path.dirname(OUT), { recursive: true });
  run('ffmpeg', ['-y', '-loglevel', 'error', '-i', silent, '-i', wav, '-map', '0:v:0', '-map', '1:a:0', '-c:v', 'copy', '-c:a', 'aac', '-b:a', '192k', '-ar', '48000', '-ac', '2', '-movflags', '+faststart', OUT]);
  console.log(`${OUT}: ${(statSync(OUT).size / 1e6).toFixed(2)} MB, ${((Date.now() - started) / 1000).toFixed(0)} s in all`);
}

main().catch((e) => {
  console.error(e);
  process.exit(1);
});
