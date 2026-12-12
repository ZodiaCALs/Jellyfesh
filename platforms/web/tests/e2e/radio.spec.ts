// Radio in Jellyfesh Web (ADR-0035), against the mock Subsonic server: For You's card asks for liked
// songs first; started from Favourites with the server's starred songs, Radio plays one of them and
// queues songs like them (the plugin's `similar`, which asks getSimilarSongs), says "Playing from
// Radio" in the player bar and over the queue, and Stop Radio takes its songs still to come out of
// the queue. Then For You's card starts it again.

import { expect, type Page, test } from '@playwright/test';
import { nav, openApp, signInSubsonic, snapshot } from './helpers';

test.describe.configure({ mode: 'serial' });

let page: Page;

/** The starred songs of the mock server's account, and the songs it answers as similar. */
const STARRED = ['Rope and Mast', 'Still Water'];
const SIMILAR = ['Morning Harbour', 'Lanterns'];

async function queueTitles(): Promise<string[]> {
  return page.evaluate(() => {
    const player = (globalThis as any).jellyfesh.player;
    return player.window(0, player.queue.length).map((row: { title: string }) => row.title);
  });
}

test.beforeAll(async ({ browser }) => {
  page = await browser.newPage();
  await openApp(page);
});

test.afterAll(async () => {
  await page.close();
});

test('For You asks for liked songs before Radio can start', async () => {
  await nav(page, 'For You').click();
  const card = page.getByRole('region', { name: 'Radio' });
  await expect(card.getByText('Like a few songs, then start Radio.')).toBeVisible();
  await expect(card.getByRole('button', { name: 'Start Radio' })).toBeHidden();
});

test('starts from the server’s starred songs on Favourites and queues songs like them', async () => {
  await signInSubsonic(page);
  await nav(page, 'Favourites').click();
  await expect(page.getByRole('region', { name: 'Subsonic' }).getByText('Updated just now')).toBeVisible();
  await page.getByRole('button', { name: 'Radio', exact: true }).click();
  await expect.poll(async () => (await snapshot(page)).title, { timeout: 30_000 }).toMatch(new RegExp(`^(${STARRED.join('|')})$`));
  // A few songs after it, some of them the server's songs like it.
  await expect.poll(async () => (await queueTitles()).some((title) => SIMILAR.includes(title)), { timeout: 30_000 }).toBe(true);
  // Four songs may play (two starred, two like them): each comes back only after all the others.
  const titles = await queueTitles();
  const kinds = new Set(titles).size;
  expect(kinds).toBeGreaterThan(2);
  for (let i = 0; i + kinds <= titles.length; i++) expect(new Set(titles.slice(i, i + kinds)).size).toBe(kinds);
  await expect(page.getByRole('region', { name: 'Now Playing' }).getByRole('button', { name: 'Playing from Radio' })).toBeVisible();
});

test('says so over the queue, and Stop Radio takes its songs to come out', async () => {
  const current = (await snapshot(page)).title;
  await page.getByRole('region', { name: 'Now Playing' }).getByRole('button', { name: 'Playing from Radio' }).click();
  const status = page.getByRole('status').filter({ hasText: 'Playing from Radio' });
  await expect(status).toBeVisible();
  await status.getByRole('button', { name: 'Stop Radio' }).click();
  await expect(status).toBeHidden();
  await expect.poll(async () => (await snapshot(page)).queueLength).toBe(1);
  expect((await snapshot(page)).title).toBe(current);
  await page.keyboard.press('Escape');
  await expect(page.getByRole('region', { name: 'Now Playing' }).getByRole('button', { name: 'Playing from Radio' })).toBeHidden();
});

test('For You’s card starts Radio, and stops it', async () => {
  await nav(page, 'For You').click();
  const card = page.getByRole('region', { name: 'Radio' });
  await expect(card.getByText('Songs like your favourites, from your library and your sources.')).toBeVisible();
  await card.getByRole('button', { name: 'Start Radio' }).click();
  await expect(card.getByText('Playing from Radio')).toBeVisible();
  await expect.poll(async () => (await snapshot(page)).queueLength, { timeout: 30_000 }).toBeGreaterThan(1);
  await card.getByRole('button', { name: 'Stop Radio' }).click();
  await expect(card.getByRole('button', { name: 'Start Radio' })).toBeVisible();
});
