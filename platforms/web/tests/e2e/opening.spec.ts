// The opening animation (ADR-0047; docs/ui.md, "Opening Animation"): the app icon draws itself over the
// window while the app loads underneath. It is in the page's first paint, before the app is there; gone
// after 1.5 s whatever the app does; a click ends it and reaches nothing, a key ends it and acts; the
// guides wait for its end; the switch in Settings turns it off, and plays it once when turned on; with
// Reduce Motion nothing moves. Test runs have it only with &opening.
//
// With JF_SHOTS=<folder>, it keeps its frames there, light and dark, on a computer and on a phone.

import { join } from 'node:path';
import { expect, type Page, test } from '@playwright/test';
import { nav } from './helpers';

const SHOTS = process.env.JF_SHOTS;

const cover = (page: Page) => page.locator('body > .opening');
/** When the cover came and went, in ms since the page began, as the page itself sees it. */
const seen = (page: Page) => page.evaluate(() => (window as any).seen as { from: number | null; until: number | null });
const home = (page: Page) => page.getByRole('heading', { name: 'Home', level: 1 });
/** What the page's own policy refused: its script must be allowed, by its hash. */
let refused: string[] = [];

test.beforeEach(async ({ page }) => {
  refused = [];
  page.on('console', (message) => {
    if (/Content Security Policy/i.test(message.text())) refused.push(message.text());
  });
  await page.addInitScript(() => {
    const seen = ((window as any).seen = { from: null as number | null, until: null as number | null });
    new MutationObserver(() => {
      const there = document.querySelector('body > .opening') !== null;
      if (there && seen.from === null) seen.from = performance.now();
      if (!there && seen.from !== null && seen.until === null) seen.until = performance.now();
    }).observe(document, { childList: true, subtree: true });
  });
});

test.afterEach(() => {
  expect(refused).toEqual([]);
});

test('it is there before the app is, and gone after 1.5 s', async ({ page }) => {
  // The app is slow to come: its script waits.
  let release = () => {};
  const held = new Promise<void>((resolve) => (release = resolve));
  await page.route('**/assets/index-*.js', async (route) => {
    await held;
    await route.continue();
  });
  await page.goto('./?e2e&opening', { waitUntil: 'commit' });
  await expect(cover(page)).toBeVisible();
  await expect(page.locator('#app')).toBeEmpty();
  // Not for screen readers, and the focus is not its own.
  await expect(cover(page)).toHaveAttribute('aria-hidden', 'true');
  expect(await cover(page).locator('button, a, [tabindex]').count()).toBe(0);
  expect(await page.evaluate(() => document.activeElement === document.body)).toBe(true);
  const box = (await cover(page).boundingBox())!;
  const window = page.viewportSize()!;
  expect(box).toEqual({ x: 0, y: 0, ...window });
  // It goes at its time, though nothing is under it yet.
  await expect(cover(page)).toHaveCount(0);
  const { from, until } = await seen(page);
  expect(until! - from!).toBeGreaterThan(1450);
  expect(until! - from!).toBeLessThan(1900);
  await expect(page.locator('#app')).toBeEmpty();
  release();
  await expect(home(page)).toBeVisible();
});

test('the app under it is ready as soon as without it', async ({ page }) => {
  await page.goto('./?e2e&opening');
  await expect(home(page)).toBeVisible();
  // The app came while the cover was still there: it did not wait.
  const ready = await page.evaluate(() => (globalThis as any).jellyfesh !== undefined && document.querySelector('body > .opening') !== null);
  expect(ready).toBe(true);
});

test('a click ends it and reaches nothing under it, however long it is held', async ({ page }) => {
  await page.goto('./?e2e&opening');
  await expect(home(page)).toBeVisible();
  await expect(cover(page)).toBeVisible();
  const albums = (await nav(page, 'Albums').boundingBox())!;
  await page.mouse.move(albums.x + 20, albums.y + 10);
  await page.mouse.down();
  const pressed = await page.evaluate(() => performance.now());
  await expect(cover(page)).toHaveCount(0);
  expect((await seen(page)).until! - pressed).toBeLessThan(400);
  // Let go where a button is now.
  await page.mouse.up();
  await page.waitForTimeout(100);
  await expect(home(page)).toBeVisible();
  // The next click is the page's.
  await page.waitForTimeout(450);
  await nav(page, 'Albums').click();
  await expect(page.getByRole('heading', { name: 'Albums', level: 1 })).toBeVisible();
});

test('a tap ends it, too', async ({ browser }) => {
  const context = await browser.newContext({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });
  const page = await context.newPage();
  await page.goto('./?e2e&opening');
  await expect(home(page)).toBeVisible();
  await expect(cover(page)).toBeVisible();
  const search = page.getByRole('navigation', { name: 'Library sections' }).last().getByRole('button', { name: 'Search' });
  const box = (await search.boundingBox())!;
  await page.touchscreen.tap(box.x + box.width / 2, box.y + box.height / 2);
  await expect(cover(page)).toHaveCount(0);
  await expect(home(page)).toBeVisible();
  await search.tap();
  await expect(page.getByRole('heading', { name: 'Search', level: 1 })).toBeVisible();
  await context.close();
});

test('a key ends it and does what it does', async ({ page }) => {
  await page.goto('./?e2e&opening');
  await expect(home(page)).toBeVisible();
  await expect(cover(page)).toBeVisible();
  const pressed = await page.evaluate(() => performance.now());
  await page.keyboard.press('Control+f');
  await expect(cover(page)).toHaveCount(0);
  expect((await seen(page)).until! - pressed).toBeLessThan(400);
  await expect(page.getByRole('searchbox', { name: 'Search' })).toBeFocused();
});

test('the guides wait for its end', async ({ page }) => {
  await page.goto('./?e2e&opening&welcome');
  await expect(home(page)).toBeVisible();
  await expect(cover(page)).toBeVisible();
  const welcome = page.getByRole('dialog', { name: 'Welcome to Jellyfesh' });
  await expect(welcome).toHaveCount(0);
  await expect(welcome).toBeVisible();
  await expect(cover(page)).toHaveCount(0);
});

test('its switch in Settings turns it off for the next start, and plays it once when turned on', async ({ page }) => {
  await page.goto('./?e2e');
  await expect(home(page)).toBeVisible();
  // A test run without &opening has none.
  expect((await seen(page)).from).toBeNull();
  await nav(page, 'Settings').click();
  await page.getByRole('tab', { name: 'Appearance' }).click();
  const group = page.getByRole('region', { name: 'Opening Animation' });
  const on = group.getByRole('switch', { name: /^Opening Animation/ });
  await expect(group.getByText('The Jellyfesh icon draws itself when the app opens.')).toBeVisible();
  await expect(on).toBeChecked();
  await on.uncheck();
  // Applied at once: not one of the looks that are tried.
  await expect(page.getByRole('region', { name: 'Trying a new look.' })).toHaveCount(0);
  await expect(cover(page)).toHaveCount(0);
  await page.goto('./?e2e&opening');
  await expect(home(page)).toBeVisible();
  expect((await seen(page)).from).toBeNull();

  await nav(page, 'Settings').click();
  await page.getByRole('tab', { name: 'Appearance' }).click();
  await on.check();
  await expect(cover(page)).toBeVisible();
  await expect(cover(page)).toHaveCount(0);
  await expect(on).toBeChecked();
  await expect(on).toBeFocused();
});

test('with Reduce Motion the finished icon fades in and out', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.goto('./?e2e&opening', { waitUntil: 'commit' });
  await expect(cover(page)).toBeVisible();
  const moving = await cover(page).evaluate((element) =>
    element.getAnimations({ subtree: true }).map((animation) => (animation as CSSAnimation).animationName).sort(),
  );
  expect(moving).toEqual(['opening-in', 'opening-out']);
  await expect(cover(page)).toHaveCount(0);
  const { from, until } = await seen(page);
  expect(until! - from!).toBeGreaterThan(900);
  expect(until! - from!).toBeLessThan(1350);
});

// Its frames: the cover's clock stands still, and every animation is put at the same moment.
for (const [form, viewport] of Object.entries({ computer: { width: 1280, height: 800 }, phone: { width: 390, height: 844 } })) {
  for (const colorScheme of ['light', 'dark'] as const) {
    test(`it draws the icon as the design says, on a ${form}, ${colorScheme}`, async ({ browser }) => {
      const context = await browser.newContext({ viewport, colorScheme });
      const page = await context.newPage();
      await page.addInitScript(() => {
        const wait = window.setTimeout;
        window.setTimeout = ((act: () => void, ms?: number, ...rest: unknown[]) => (ms === 1240 || ms === 1500 ? 0 : wait(act, ms, ...rest))) as typeof setTimeout;
      });
      await page.goto('./?e2e&opening', { waitUntil: 'commit' });
      await expect(cover(page)).toBeVisible();
      const at = (ms: number) =>
        cover(page).evaluate((element, ms) => {
          for (const animation of element.getAnimations({ subtree: true })) {
            animation.pause();
            animation.currentTime = ms;
          }
        }, ms);
      const drawn = (selector: string) =>
        cover(page)
          .locator(selector)
          .evaluateAll((all) => all.map((element) => Number.parseFloat(getComputedStyle(element).strokeDashoffset)));
      for (const ms of [0, 120, 240, 360, 500, 640, 760, 900, 1000, 1100, 1240, 1400]) {
        await at(ms);
        if (SHOTS) await page.screenshot({ path: join(SHOTS, `opening-${form}-${colorScheme}-${String(ms).padStart(4, '0')}.png`) });
      }
      // Half way: the inner arc is there, the outer nearly, the middle tentacle before the outermost ones.
      await at(600);
      expect((await drawn('.inner')).every((left) => left === 0)).toBe(true);
      expect((await drawn('.outer')).every((left) => left > 0 && left < 0.2)).toBe(true);
      const [outermost, next, middle] = await drawn('.tentacle');
      expect(middle).toBeLessThan(next);
      expect(next).toBeLessThan(outermost);
      // Every stroke is whole before the jellyfish has taken its stroke, and the icon is in the middle.
      await at(1240);
      expect((await drawn('.draw')).every((left) => left === 0)).toBe(true);
      const icon = (await cover(page).locator('.icon').boundingBox())!;
      expect(icon.width).toBeCloseTo(form === 'phone' ? 112 : 132, 0);
      expect(icon.x + icon.width / 2).toBeCloseTo(viewport.width / 2, 0);
      const field = await cover(page).evaluate((element) => getComputedStyle(element).backgroundColor);
      expect(field).toBe(colorScheme === 'dark' ? 'rgb(10, 16, 22)' : 'rgb(238, 243, 249)');
      await context.close();
    });
  }
}
