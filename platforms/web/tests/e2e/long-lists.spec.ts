// Long lists (docs/web.md, "Long lists"): Songs and Albums of a library with thousands of songs are as high as they are
// from the first frame, draw only what is near the screen, are read where they are looked at, and Back finds its place
// deep in them; a playlist says how long it is; and the keyboard goes on past what was drawn. The library is invented and
// written straight into the browser's store, as a scan leaves it.

import { expect, type Page, test } from '@playwright/test';
import { nav, openApp, settled, SHOWN } from './helpers';

const SONGS = 3_000;

test.describe.configure({ mode: 'serial' });

let page: Page;

test.beforeAll(async ({ browser }) => {
  page = await browser.newPage({ viewport: { width: 1280, height: 800 } });
  await openApp(page);
  await page.evaluate(async (songs) => {
    const open = indexedDB.open('jellyfesh-library');
    const db = await new Promise<IDBDatabase>((done, fail) => {
      open.onsuccess = () => done(open.result);
      open.onerror = () => fail(open.error);
    });
    const change = db.transaction(['folders', 'tracks'], 'readwrite');
    change.objectStore('folders').put({ id: 1, name: 'Music', addedAt: 1.7e12, lastScan: { at: 1.7e12, added: songs, updated: 0, removed: 0, errors: 0 } });
    const number = (n: number) => String(n).padStart(4, '0');
    for (let n = 0; n < songs; n += 1) {
      const album = Math.floor(n / 8);
      const artist = `Harbour Band ${number(Math.floor(album / 3))}`;
      const path = `${artist}/Tide ${number(album)}/${(n % 8) + 1} Song ${number(n)}.flac`;
      change.objectStore('tracks').put({
        key: `1/${path}`, folder: 1, path, title: `Song ${number(n)}`, artist, artist_values: [artist], explicit_artists: [], album: `Tide ${number(album)}`,
        album_artist: artist, year: 2000, track_no: (n % 8) + 1, disc_no: 1, duration_ms: 60_000, replaygain: null, artwork: null, lyrics_path: null,
        size: 1_000 + n, modified_ms: 1.7e12 + n, added_ms: 1.7e12 + album, codec: 'FLAC', sample_rate: 44_100, bitrate_kbps: 900, genre: null, language: null,
      });
    }
    await new Promise<void>((done, fail) => {
      change.oncomplete = () => done();
      change.onerror = () => fail(change.error);
    });
    db.close();
  }, SONGS);
  await page.reload();
  await expect(page.getByRole('heading', { name: 'Home', level: 1 })).toBeVisible();
});

test.afterAll(() => page.close());

const column = (top?: number) =>
  page.evaluate(async (top) => {
    const main = document.querySelector('#main')!;
    if (top !== undefined) main.scrollTop = top;
    await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
    return { top: main.scrollTop, height: main.scrollHeight };
  }, top);
/** What of a list is in sight, top to bottom, and how many cells it has in the page. */
const sight = (list: string, name: string) =>
  page.evaluate(
    ({ list, name }) => {
      const cells = [...document.querySelectorAll(`.route:not([inert]) ${list} > :not([aria-hidden])`)];
      const seen = cells.filter((cell) => {
        const { top, bottom } = cell.getBoundingClientRect();
        return bottom > 0 && top < innerHeight;
      });
      return { drawn: cells.length, seen: seen.map((cell) => cell.querySelector(name)?.textContent?.trim()) };
    },
    { list, name },
  );

test('Songs is as high as it is at once, draws what is near the screen, and the scroll bar reaches all of it', async () => {
  await nav(page, 'Songs').click();
  await expect(page.getByRole('button', { name: 'Play Song 0000' })).toBeVisible();
  const { height } = await column();
  expect(height).toBeGreaterThan(SONGS * 52);
  expect(height).toBeLessThan(SONGS * 52 + 500);
  expect((await sight('.rows', '.title')).drawn).toBeLessThan(60);

  // In one go to the middle, and on by the wheel: the rows that show follow each other, and the list is as high.
  const order = await page.evaluate(() => (globalThis as any).jellyfesh.library.songs('artist', false, 0, 10_000).map((song: any) => song.title));
  for (const top of [SONGS * 26, SONGS * 26 + 240, 1_000]) {
    expect((await column(top)).height).toBe(height);
    const { drawn, seen } = await sight('.rows', '.title');
    expect(drawn).toBeLessThan(60);
    expect(seen.length).toBeGreaterThanOrEqual(14);
    const first = order.indexOf(seen[0]);
    expect(seen).toEqual(order.slice(first, first + seen.length));
    expect(Math.abs(first * 52 - top)).toBeLessThan(300);
  }
  await column(height);
  expect((await sight('.rows', '.title')).seen.at(-1)).toBe(order.at(-1));
});

test('the keyboard goes on from row to row past what was drawn', async () => {
  await column(0);
  const songs = page.locator(SHOWN);
  await songs.getByRole('button', { name: 'Play Song 0000' }).focus();
  // Each row has its main button, its heart and More.
  for (let press = 0; press < 3 * 60; press += 1) await page.keyboard.press('Tab');
  await expect(songs.getByRole('button', { name: 'Play Song 0060' })).toBeFocused();
  await expect(songs.getByRole('button', { name: 'Play Song 0060' })).toBeInViewport();
});

test('Back finds its place deep in Albums, and the card that was opened', async () => {
  await nav(page, 'Albums').click();
  await expect(page.getByRole('button', { name: 'Open Tide 0000' })).toBeVisible();
  await settled(page);
  const { height } = await column(12_000);
  const before = await sight('.grid', '.title');
  expect(before.drawn).toBeLessThan(60);
  const title = before.seen[5]!;
  const card = page.locator(SHOWN).getByRole('button', { name: `Open ${title}` });
  const at = (await card.boundingBox())!;
  await card.click();
  await expect(page.getByRole('heading', { name: title, level: 1 })).toBeVisible();
  await settled(page);
  await page.getByRole('button', { name: 'Back' }).click();
  await expect(card).toBeVisible();
  // At once, and not only when everything has come to rest.
  expect(await column()).toEqual({ top: 12_000, height });
  expect((await sight('.grid', '.title')).seen).toEqual(before.seen);
  await settled(page);
  const back = (await card.boundingBox())!;
  expect([back.x, back.y].map(Math.round)).toEqual([at.x, at.y].map(Math.round));
  await expect(card).toBeFocused();
});

test('sorted another way, a list shows the other order from where it stands', async () => {
  await nav(page, 'Songs').click();
  await column(SONGS * 26);
  await page.locator(SHOWN).getByLabel('Descending').or(page.locator(SHOWN).getByRole('button', { name: 'Descending' })).first().click();
  await settled(page);
  const order = await page.evaluate(() => (globalThis as any).jellyfesh.library.songs('artist', true, 0, 10_000).map((song: any) => song.title));
  const { seen } = await sight('.rows', '.title');
  const first = order.indexOf(seen[0]);
  expect(seen).toEqual(order.slice(first, first + seen.length));
  await page.locator(SHOWN).getByRole('button', { name: 'Descending' }).click();
});

test('a long playlist says how long it is, and where in it a row stands', async () => {
  await page.evaluate(() => {
    const { library, collections, nav } = (globalThis as any).jellyfesh;
    const songs = library.songs('artist', false, 0, 2_000).map((item: unknown) => ({ plugin: 'library', item }));
    let id = 0;
    collections.update((inner: any) => {
      id = inner.create_playlist('Every Tide', 1.7e12);
      inner.add_to_playlist(id, JSON.stringify(songs), undefined, 1.7e12);
    });
    nav.open({ view: 'playlist', id });
  });
  await expect(page.getByRole('heading', { name: 'Every Tide', level: 1 })).toBeVisible();
  await settled(page);
  const rows = page.locator(SHOWN).getByRole('listitem');
  await expect(rows.first()).toHaveAttribute('aria-setsize', '2000');
  await column(52_000);
  const places = await rows.evaluateAll((all) => all.map((row) => Number(row.getAttribute('aria-posinset'))));
  expect(places.length).toBeLessThan(60);
  expect(places).toEqual(places.map((_, index) => places[0] + index));
  expect(places[0]).toBeGreaterThan(900);
});
