// A source that is busy (ADR-0053; docs/busy-sources.md): a Shuffle of its long playlist asks again by
// itself, and what came plays meanwhile. The notice says what the list waits for, with Cancel; a list that
// ends early says how much of it is in the queue and why, and goes by itself. The mock Jellyfin server
// answers 429 for a while (tests/mock/jellyfin.mjs), and the waits are the core's own: 2 seconds, then 5.
//
// With JF_SHOTS=<folder>, it keeps pictures of the notice there.

import { join } from 'node:path';
import { expect, type Page, type Request, test } from '@playwright/test';
import { JELLYFIN, nav, openApp, signInJellyfinQuickConnect, snapshot } from './helpers';
import { audit } from './shapes';

const SHOTS = process.env.JF_SHOTS;

test.describe.configure({ mode: 'serial' });

let page: Page;
/** The pages of the playlist that were asked for, by where they start. */
let asked: number[] = [];

const mock = async (change: object) => {
  const answer = await page.request.post(`${JELLYFIN}/__mock/playlists`, { data: change });
  expect(answer.status()).toBe(204);
};
const notice = () => page.locator('.toasts .gathering');
/** What a screen reader hears of it. */
const heard = () => page.locator('.toasts > [aria-live="polite"]');
const queued = async () => (await snapshot(page)).queueLength;
const problem = () => page.evaluate(() => (globalThis as any).jellyfesh.player.problem as string | null);
const change = (part: object) => page.evaluate((part) => (globalThis as any).jellyfesh.settings.update((d: any) => Object.assign(d, part)), part);

/** Does something with the playlist from its card's menu. */
async function choose(command: string) {
  asked = [];
  await nav(page, 'Playlists').click();
  await page.getByRole('button', { name: 'More for Evening Walk' }).click();
  await page.getByRole('menuitem', { name: command, exact: true }).click();
}
const shuffle = () => choose('Shuffle');

async function shoot(name: string) {
  if (!SHOTS) return;
  for (const appearance of ['light', 'dark']) {
    await change({ appearance });
    await page.waitForTimeout(400);
    await page.screenshot({ path: join(SHOTS, `busy-${name}-${appearance}.png`) });
  }
  await change({ appearance: 'light' });
}

test.beforeAll(async ({ browser }) => {
  page = await browser.newPage({ viewport: { width: 1280, height: 800 } });
  page.on('request', (request: Request) => {
    const url = new URL(request.url());
    if (/^\/Playlists\/.*\/Items$/.test(url.pathname) && Number(url.searchParams.get('limit')) === 200) asked.push(Number(url.searchParams.get('startIndex') ?? 0));
  });
  await openApp(page);
  await signInJellyfinQuickConnect(page);
});

test.afterAll(async () => {
  await mock({});
  await page.close();
});

test('a busy source is asked again by itself, and what came plays meanwhile', async () => {
  await mock({ songs: 450, from: 200, busy: 2 });
  await shuffle();
  // Two seconds are no reason to shuffle a part: the notice says why it takes longer.
  await expect(notice()).toContainText('Loading Songs… 200 of 450');
  await expect(notice()).toContainText('Jellyfin is busy. The rest will load by itself.');
  await expect(notice().getByRole('button', { name: 'Cancel' })).toBeVisible();
  await expect(heard()).toHaveText('Jellyfin is busy. The rest will load by itself.');
  expect(await queued()).toBe(0);
  // Five more are: the 200 songs play, and the notice stays.
  await expect.poll(queued, { timeout: 8_000 }).toBe(200);
  await expect(notice()).toContainText('Jellyfin is busy.');
  await expect.poll(async () => (await snapshot(page)).playing).toBe(true);
  expect((await audit(page)).problems).toEqual([]);
  await shoot('waiting');
  // The page it had asked for comes, and the last one a second later: shuffled in behind the music.
  await expect.poll(queued, { timeout: 15_000 }).toBe(450);
  await expect(notice()).toHaveCount(0);
  await expect(heard()).toHaveText('');
  expect(asked).toEqual([0, 200, 200, 200, 400]);
  expect((await snapshot(page)).playing).toBe(true);
  // It never was a problem of the music.
  expect(await problem()).toBeNull();
  await expect(page.locator('.banner')).toHaveCount(0);
});

test('Cancel stops asking, and the songs that came stay', async () => {
  await mock({ songs: 450, from: 200, busy: 9 });
  await shuffle();
  await expect.poll(queued, { timeout: 8_000 }).toBe(200);
  await notice().getByRole('button', { name: 'Cancel' }).click();
  await expect(notice()).toHaveCount(0);
  const before = asked.length;
  await page.waitForTimeout(6_500);
  expect(asked).toHaveLength(before);
  expect(await queued()).toBe(200);
  expect((await snapshot(page)).playing).toBe(true);
});

test('something else played stops it, too', async () => {
  await mock({ songs: 450, from: 200, busy: 9 });
  await shuffle();
  await expect.poll(queued, { timeout: 8_000 }).toBe(200);
  await nav(page, 'Home').click();
  await page.getByRole('region', { name: 'Jellyfin' }).getByRole('button', { name: 'Open Albums' }).click();
  await page.getByRole('button', { name: 'Open Slow Tide' }).click();
  await page.getByRole('button', { name: 'Play Morning Harbour' }).click();
  await expect(notice()).toHaveCount(0);
  await expect.poll(queued).toBeLessThan(200);
});

test('a list that ends early says how much of it is in the queue, and why', async () => {
  await mock({ songs: 450, from: 200, broken: true });
  await shuffle();
  await expect.poll(queued).toBe(200);
  const lines = notice().locator('.words p');
  await expect(lines).toHaveText(['200 of 450 songs are in the queue.', /^Jellyfin: .+/]);
  await expect(heard()).toHaveText(/^200 of 450 songs are in the queue\. Jellyfin: .+/);
  // Nothing to cancel, and on the web nothing that asks for the rest.
  await expect(notice().getByRole('button')).toHaveCount(1);
  await expect(notice().getByRole('button', { name: 'Close' })).toBeVisible();
  // It took no focus.
  expect(await notice().evaluate((element) => element.contains(document.activeElement))).toBe(false);
  expect((await audit(page)).problems).toEqual([]);
  await shoot('ended');
  // Ten seconds, though not while the pointer is on it.
  await notice().hover();
  await page.waitForTimeout(10_500);
  await expect(notice()).toBeVisible();
  await page.mouse.move(5, 700);
  await expect(notice()).toHaveCount(0, { timeout: 12_000 });

  await shuffle();
  await expect(notice().getByRole('button', { name: 'Close' })).toBeVisible();
  await notice().getByRole('button', { name: 'Close' }).click();
  await expect(notice()).toHaveCount(0);
  expect(await queued()).toBe(200);
  expect(await problem()).toBeNull();
});

test('a source that cannot be reached is waited for the same way', async () => {
  await mock({ songs: 450 });
  // The network is gone for one page.
  let gone = 1;
  await page.context().route(/\/Playlists\/.*startIndex=200/, async (route) => {
    if (gone-- > 0) await route.abort('connectionrefused');
    else await route.continue();
  });
  await shuffle();
  await expect(notice()).toContainText('Jellyfin can’t be reached. The rest will load by itself.');
  await expect.poll(queued, { timeout: 15_000 }).toBe(450);
  await expect(notice()).toHaveCount(0);
  await page.context().unroute(/\/Playlists\/.*startIndex=200/);
});

test('what does not gather the whole list says that the source is busy, and changes nothing', async () => {
  const before = await queued();
  await mock({ songs: 450, from: 100, busy: 99 });
  for (const command of ['Play', 'Play Next', 'Play Last']) {
    await choose(command);
    const message = page.locator('.toasts > .toast', { hasText: 'Jellyfin is busy. Try again in a minute.' });
    await expect(message.last(), command).toBeVisible();
    expect(await queued(), command).toBe(before);
    await expect(message, command).toHaveCount(0, { timeout: 10_000 });
  }
});

test('on a phone and in every language the notice fits, with a long name', async () => {
  // As the longest source's.
  await page.evaluate(() => {
    const plugin = (globalThis as any).jellyfesh.sources.host.plugins.find((p: any) => p.id === 'org.jellyfesh.jellyfin');
    Object.defineProperty(plugin, 'name', { configurable: true, get: () => 'NetEase Cloud Music (Unofficial)' });
  });
  const touch = await page.context().newCDPSession(page);
  const finger = (enabled: boolean) => touch.send('Emulation.setTouchEmulationEnabled', { enabled });
  const fits = async (state: string) => {
    for (const [width, height] of [[390, 844], [320, 568], [1280, 800]]) {
      await page.setViewportSize({ width, height });
      await finger(width < 1000);
      for (const language of ['en', 'ja', 'zh-Hans', 'zh-Hant']) {
        await change({ language });
        const where = `${state}, ${width} px, ${language}`;
        await expect(notice(), where).toContainText('NetEase Cloud Music (Unofficial)');
        const box = (await notice().boundingBox())!;
        expect(box.x, where).toBeGreaterThanOrEqual(16);
        expect(box.x + box.width, where).toBeLessThanOrEqual(width - 16);
        expect(await notice().evaluate((element) => element.scrollWidth - element.clientWidth), where).toBeLessThanOrEqual(1);
        // It wraps only where the window's whole width is not enough.
        if (width < 1000) expect(box.width, where).toBeGreaterThan(width - 60);
        expect((await audit(page)).problems, where).toEqual([]);
        if (SHOTS && width < 1000) {
          await page.waitForTimeout(150);
          await page.screenshot({ path: join(SHOTS, `busy-${state}-${width}-${language}.png`), clip: { x: 0, y: 0, width, height: 200 } });
        }
      }
    }
    await change({ language: 'en' });
    await page.setViewportSize({ width: 1280, height: 800 });
  };
  try {
    // Asked again after 2 seconds, 5, 15 and 30: it waits long enough to look at.
    await mock({ songs: 450, from: 0, busy: 9 });
    await shuffle();
    // Nothing came yet, so there is nothing to count.
    await expect(notice()).toHaveText('NetEase Cloud Music (Unofficial) is busy. The rest will load by itself. Cancel');
    await fits('nothing');
    await notice().getByRole('button', { name: 'Cancel' }).click();
    await mock({ songs: 450, from: 200, busy: 9 });
    await shuffle();
    await expect.poll(queued, { timeout: 8_000 }).toBe(200);
    await fits('waiting');
    await notice().getByRole('button', { name: 'Cancel' }).click();
    await mock({ songs: 450, from: 200, broken: true });
    await shuffle();
    // While Close has the focus, it stays.
    await notice().getByRole('button', { name: 'Close' }).focus();
    await fits('ended');
    await notice().getByRole('button').click();
  } finally {
    await finger(false);
    await change({ language: 'en' });
    await page.setViewportSize({ width: 1280, height: 800 });
  }
});
