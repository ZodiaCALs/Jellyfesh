// A source's library in Jellyfesh Web (plugin API 1.3), against the mock Subsonic server: its
// starred songs, albums and artists on Favourites and its playlists on Playlists (ADR-0024),
// Save as Playlist… from one of them, the quality menu with the levels the plugin lists
// (ADR-0026), and Download, which saves the file through the browser and says so when the server
// refuses the account (Subsonic answers HTTP 200 with error 50 in JSON, which is never saved).

import { readFileSync } from 'node:fs';
import { expect, type Page, test } from '@playwright/test';
import { nav, openAlbum, openApp, SHOWN, signInSubsonic, SUBSONIC, waitPlaying } from './helpers';

test.describe.configure({ mode: 'serial' });

let page: Page;

test.beforeAll(async ({ browser }) => {
  page = await browser.newPage();
  await openApp(page);
  await signInSubsonic(page);
});

test.afterAll(async () => {
  await page.close();
});

test('shows the server’s starred songs, albums and artists on Favourites', async () => {
  await nav(page, 'Favourites').click();
  const section = page.getByRole('region', { name: 'Subsonic' });
  await expect(section.getByText('Updated just now')).toBeVisible();
  // Newest star first.
  const songs = section.getByRole('group', { name: 'Songs' });
  await expect(songs.getByRole('button', { name: /^Play / })).toHaveText([/Rope and Mast/, /Still Water/]);
  await expect(section.getByRole('group', { name: 'Albums' }).getByRole('button', { name: 'Open Paper Lanterns' })).toBeVisible();
  await expect(section.getByRole('group', { name: 'Artists' }).getByRole('button', { name: 'Open Tidal Choir' })).toBeVisible();
  // Nothing is hearted here, so the page has no empty state, and a starred song plays.
  await expect(page.getByRole('heading', { name: 'No Favourites Yet' })).toBeHidden();
  await songs.getByRole('button', { name: 'Play Still Water' }).click();
  await waitPlaying(page, 'Still Water');
});

test('Albums and Artists add the server’s liked albums and followed artists (v0.0.10)', async () => {
  await nav(page, 'Albums').click();
  const albums = page.getByRole('region', { name: 'Subsonic' });
  await expect(albums.getByRole('button', { name: 'Open Paper Lanterns' })).toBeVisible();
  await expect(albums.getByText(/^Updated /)).toBeVisible();
  if (process.env.JF_SHOTS) await page.screenshot({ path: `${process.env.JF_SHOTS}/albums-sources-light.png`, animations: 'disabled' });
  await nav(page, 'Artists').click();
  const artists = page.getByRole('region', { name: 'Subsonic' });
  await expect(artists.getByRole('button', { name: 'Open Tidal Choir' })).toBeVisible();
  if (process.env.JF_SHOTS) await page.screenshot({ path: `${process.env.JF_SHOTS}/artists-sources-light.png`, animations: 'disabled' });
  // Read-only, as on Favourites: the section's cards open their pages.
  await artists.getByRole('button', { name: 'Open Tidal Choir' }).click();
  await expect(page.getByRole('heading', { name: 'Tidal Choir', level: 1 })).toBeVisible();
});

test('shows the server’s playlists on Playlists, and saves one as a Jellyfesh playlist', async () => {
  await nav(page, 'Playlists').click();
  const section = page.getByRole('region', { name: 'Subsonic' });
  await expect(section.getByRole('button', { name: 'Open Evening Walk' })).toBeVisible();
  // Another account's public playlist, which the person follows.
  await expect(section.getByRole('button', { name: 'Open Harbour Mornings' })).toBeVisible();
  await section.getByRole('button', { name: 'Open Evening Walk' }).click();
  await expect(page.getByRole('heading', { name: 'Evening Walk', level: 1 })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Play Night Ferry' })).toBeVisible();

  await page.getByRole('button', { name: 'More for Evening Walk' }).click();
  await page.getByRole('menuitem', { name: 'Save as Playlist…' }).click();
  const naming = page.getByRole('dialog', { name: 'Save as Playlist' });
  await expect(naming.getByLabel('Name')).toHaveValue('Evening Walk');
  await naming.getByLabel('Name').fill('Evening Walk, Kept');
  await naming.getByRole('button', { name: 'Save' }).click();
  await expect(page.getByText('Saved as “Evening Walk, Kept”')).toBeVisible();

  await nav(page, 'Playlists').click();
  await page.getByRole('button', { name: 'Open Evening Walk, Kept' }).click();
  const kept = page.getByRole('list', { name: 'Evening Walk, Kept' });
  await expect(kept.getByRole('button', { name: /^Play / })).toHaveText([/Lanterns/, /Night Ferry/, /Still Water/]);
});

test('offers the plugin’s levels in the quality menu, and reopens the song at the new one', async () => {
  await openAlbum(page, 'Subsonic', 'Slow Tide');
  await page.getByRole('button', { name: 'Play Morning Harbour' }).click();
  await waitPlaying(page, 'Morning Harbour', 1000);
  await page.getByRole('button', { name: /^Quality: / }).first().click();
  const menu = page.getByRole('menu', { name: 'Streaming Quality' });
  // The format line names the codec as people write it.
  await expect(menu.locator('.format')).toHaveText('WAV');
  await expect(menu.getByRole('menuitemradio')).toHaveText(['Auto', 'Lossless', 'High', 'Normal', 'Low']);
  await expect(menu.getByRole('menuitemradio', { name: 'Auto' })).toHaveAttribute('aria-checked', 'true');
  await menu.getByRole('menuitemradio', { name: 'High' }).click();
  await expect.poll(() => page.evaluate(() => (globalThis as any).jellyfesh.settings.value.streaming_quality)).toBe('high');
  // The song opens again at High, where it was (its stream answers ranges).
  await expect
    .poll(() => page.evaluate(() => ((globalThis as any).jellyfesh.player.trace as string[]).some((line) => / reopen \d+ at High$/.test(line))))
    .toBe(true);
  await waitPlaying(page, 'Morning Harbour', 1000);
  await page.evaluate(() => (globalThis as any).jellyfesh.settings.update((d: any) => (d.streaming_quality = 'auto')));
});

test('downloads a song’s file, and says when the server refuses one', async () => {
  await openAlbum(page, 'Subsonic', 'Slow Tide');
  const download = page.waitForEvent('download');
  await page.getByRole('button', { name: 'More for Lanterns' }).click();
  await page.getByRole('menuitem', { name: 'Download' }).click();
  // The Download sheet (ADR-0041); nothing else asks first, from an unofficial plugin either (an
  // unsigned build's): Allow Unofficial Plugins' one warning covered downloads (ADR-0033 §2).
  await page.getByRole('dialog', { name: 'Download “Lanterns”' }).getByRole('button', { name: 'Download', exact: true }).click();
  const file = await download;
  expect(file.suggestedFilename()).toBe('03 Lanterns.wav');
  expect(readFileSync((await file.path())!).subarray(0, 4).toString('latin1')).toBe('RIFF');

  // 海の灯 may not be downloaded: the server's JSON answer is not saved as a file.
  let saved = 0;
  page.on('download', () => (saved += 1));
  await openAlbum(page, 'Subsonic', 'Paper Lanterns');
  await page.getByRole('button', { name: 'More for 海の灯' }).click();
  await page.getByRole('menuitem', { name: 'Download' }).click();
  await page.getByRole('dialog', { name: 'Download “海の灯”' }).getByRole('button', { name: 'Download', exact: true }).click();
  await expect(page.getByText('Couldn’t download “海の灯”: Your Subsonic server doesn’t allow downloads for this account.')).toBeVisible();
  expect(saved).toBe(0);
});

test('imports a CSV playlist, finding songs in the sources, and exports it as CSV (v0.0.10)', async () => {
  await nav(page, 'Playlists').click();
  const csv = 'Title,Artist,Album,Duration,ISRC,Source,Link\nLanterns,Glass Harbour,Slow Tide,,,,\nAn Invented Missing Song,Nobody Known,Nowhere,,,,\n';
  await page.locator('input[type=file][accept*=".csv"]').setInputFiles({ name: 'Road Songs.csv', mimeType: 'text/csv', buffer: Buffer.from(csv) });
  const sheet = page.getByRole('dialog', { name: 'Import “Road Songs”' });
  await expect(sheet.getByText('1 of 2 songs found')).toBeVisible({ timeout: 30_000 });
  await expect(sheet.getByText('An Invented Missing Song')).toBeVisible();
  if (process.env.JF_SHOTS) await page.screenshot({ path: `${process.env.JF_SHOTS}/csv-import-result-light.png`, animations: 'disabled' });
  // Done closes the import, and the sheet's dialog reports closing as the sheet goes: that must
  // not throw.
  const errors: string[] = [];
  const onError = (error: Error) => errors.push(error.message);
  page.on('pageerror', onError);
  await sheet.getByRole('button', { name: 'Done' }).click();
  await expect(page.getByRole('heading', { name: 'Road Songs', level: 1 })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Play Lanterns' })).toBeVisible();
  await expect(sheet).toBeHidden();
  await page.evaluate(() => new Promise((resolve) => setTimeout(resolve, 50)));
  page.off('pageerror', onError);
  expect(errors).toEqual([]);

  // Export asks first: M3U8 or CSV.
  await page.getByRole('button', { name: 'More for Road Songs' }).click();
  await page.getByRole('menuitem', { name: 'Export Playlist…' }).click();
  const choice = page.getByRole('dialog', { name: 'Export “Road Songs”' });
  await expect(choice.getByRole('button', { name: 'M3U8' })).toBeVisible();
  const download = page.waitForEvent('download');
  await choice.getByRole('button', { name: 'CSV' }).click();
  const file = await download;
  expect(file.suggestedFilename()).toBe('Road Songs.csv');
  const text = readFileSync((await file.path())!, 'utf8');
  expect(text.replace(/^\uFEFF/, '').split(/\r?\n/)[0]).toMatch(/^Title,Artist,Album/);
  expect(text).toContain('Lanterns');
});

test('closing the CSV import while it searches goes on to the result, and the next import shows (v0.0.10)', async () => {
  const errors: string[] = [];
  const onError = (error: Error) => errors.push(error.message);
  page.on('pageerror', onError);
  // The server answers searches slowly here, so the sheet can be closed while they run.
  let searches = 0;
  const slow = (url: URL) => url.origin === SUBSONIC && url.pathname.startsWith('/rest/search3');
  await page.route(slow, async (route) => {
    searches += 1;
    await new Promise((resolve) => setTimeout(resolve, 2000));
    await route.continue().catch(() => {});
  });
  await nav(page, 'Playlists').click();
  const csv = 'Title,Artist,Album,Duration,ISRC,Source,Link\nLanterns,Glass Harbour,Slow Tide,,,,\nAn Invented Missing Song,Nobody Known,Nowhere,,,,\n';
  const input = page.locator('input[type=file][accept*=".csv"]');
  await input.setInputFiles({ name: 'Closed Early.csv', mimeType: 'text/csv', buffer: Buffer.from(csv) });
  const first = page.getByRole('dialog', { name: 'Import “Closed Early”' });
  await expect(first.getByText(/^Finding Songs… \d of 2$/)).toBeVisible();
  await expect.poll(() => searches).toBeGreaterThan(0);
  // Esc is Cancel while it searches: the search stops, and the result opens in a new sheet.
  await page.keyboard.press('Escape');
  await expect(first.getByText('0 of 2 songs found')).toBeVisible({ timeout: 30_000 });
  await first.getByRole('button', { name: 'Done' }).click();
  await expect(first).toBeHidden();
  await page.unroute(slow);

  // The next import shows its own sheet and ends as usual.
  await input.setInputFiles({ name: 'After Closing.csv', mimeType: 'text/csv', buffer: Buffer.from(csv) });
  const next = page.getByRole('dialog', { name: 'Import “After Closing”' });
  await expect(next.getByText('1 of 2 songs found')).toBeVisible({ timeout: 30_000 });
  await next.getByRole('button', { name: 'Done' }).click();
  await expect(page.getByRole('heading', { name: 'After Closing', level: 1 })).toBeVisible();
  await page.evaluate(() => new Promise((resolve) => setTimeout(resolve, 50)));
  page.off('pageerror', onError);
  expect(errors).toEqual([]);
});

test('For You leaves out a source that doesn’t recommend for the person (v0.0.10)', async () => {
  await openAlbum(page, 'Subsonic', 'Slow Tide');
  await page.getByRole('button', { name: 'Play Morning Harbour' }).click();
  await waitPlaying(page, 'Morning Harbour');
  await page.evaluate(() => (globalThis as any).jellyfesh.player.pause());
  await nav(page, 'For You').click();
  await expect(page.getByRole('heading', { name: 'For You', level: 1 })).toBeVisible();
  // Subsonic recommends for songs but not for the person: its for-user answers `unsupported`, so it
  // gets no shelf, no error and no Try Again (ADR-0031 §2). Because You Played needs three items an
  // artist's page gives, and the mock's artists have one album each, so the page has nothing yet.
  await expect(page.getByText('Nothing for You Yet')).toBeVisible({ timeout: 30_000 });
  await expect(page.getByRole('region', { name: 'Subsonic' })).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Try Again' })).toHaveCount(0);
  if (process.env.JF_SHOTS) await page.screenshot({ path: `${process.env.JF_SHOTS}/for-you-light.png`, animations: 'disabled' });
  // Showing the page again doesn't ask it again: still no shelf, not even a loading one.
  await nav(page, 'Home').click();
  await nav(page, 'For You').click();
  await expect(page.locator(SHOWN).getByText('Nothing for You Yet')).toBeVisible();
  await expect(page.getByRole('region', { name: 'Subsonic' })).toHaveCount(0);
});

test('on a phone, Home’s empty For You is no bigger than its heading, with room after it (v0.0.10)', async () => {
  await nav(page, 'Home').click();
  await page.setViewportSize({ width: 390, height: 844 });
  try {
    const forYou = page.getByRole('region', { name: 'For You' });
    await expect(forYou.getByRole('heading', { name: 'Nothing for You Yet' })).toBeVisible({ timeout: 30_000 });
    const layout = await forYou.evaluate((region) => {
      const title = region.querySelector('#home-for-you')!;
      const heading = [...region.querySelectorAll('h2')].find((h) => h.textContent === 'Nothing for You Yet')!;
      const text = heading.nextElementSibling!;
      let next = region.nextElementSibling;
      while (next && next.getBoundingClientRect().height === 0) next = next.nextElementSibling;
      return {
        title: parseFloat(getComputedStyle(title).fontSize),
        heading: parseFloat(getComputedStyle(heading).fontSize),
        room: next ? next.getBoundingClientRect().top - text.getBoundingClientRect().bottom : null,
      };
    });
    expect(layout.heading).toBeLessThanOrEqual(layout.title);
    expect(layout.room).not.toBeNull();
    expect(layout.room!).toBeGreaterThanOrEqual(16);
  } finally {
    await page.setViewportSize({ width: 1280, height: 800 });
  }
});
