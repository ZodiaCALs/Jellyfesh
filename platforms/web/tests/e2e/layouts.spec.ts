// The page layouts (ADR-0050; docs/ui.md, "Navigation" and "Home"): Settings › Appearance › Layout tries
// the top bar, the icon rail and the compact Home on the whole page. The top bar has the same places and
// its own search field, which opens Search over the page on screen; as the window narrows the field
// gives up width, then the names fold away. The rail is the sidebar's panel, 68 px wide. A compact Home
// has columns of small rows. Phones keep their tabs whatever is chosen. The library is a folder of
// generated songs with invented names; the source is the mock Subsonic server.
//
// With JF_SHOTS=<folder>, it keeps pictures of the layouts there: phone, tablet and desktop width, light
// and dark.

import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { type BrowserContext, expect, type Page, test } from '@playwright/test';
import { png, taggedWav } from '../mock/media.mjs';
import { SHOWN, keepLooks, nav, openApp, signInSubsonic, waitPlaying } from './helpers';
import { audit } from './shapes';

test.describe.configure({ mode: 'serial' });

const SHOTS = process.env.JF_SHOTS;
const PLACES = ['Home', 'For You', 'Albums', 'Artists', 'Songs', 'Playlists', 'Favourites'];
/** Album, artist and the cover's colours. */
const ALBUMS: [string, string, [number, number, number], [number, number, number]][] = [
  ['Kite Weather', 'Paper Moth', [160, 200, 110], [40, 110, 90]],
  ['Harbour Lights', 'Glass Tide', [70, 130, 200], [20, 40, 100]],
  ['Slow Orchard', 'Elin Marsh', [220, 150, 90], [120, 50, 70]],
  ['The Quiet Kiosk and Other Small Machines', 'Municipal Choir', [120, 120, 180], [40, 30, 80]],
  ['Copper Season', 'Rue Tamsin', [200, 120, 80], [90, 40, 50]],
  ['Winter Ferries', 'Paper Moth', [150, 190, 210], [60, 80, 120]],
  ['雨のあと', '小川 みなと', [130, 170, 170], [40, 70, 90]],
  ['Glasshouse', 'Tidal Choir', [110, 180, 140], [30, 80, 70]],
  ['Nine Bells', 'Elin Marsh', [190, 110, 150], [70, 30, 80]],
  ['Lantern Street', 'Rue Tamsin', [230, 180, 100], [140, 70, 50]],
];

let context: BrowserContext;
let page: Page;
let root: string;

test.beforeAll(async ({ browser }) => {
  test.setTimeout(120_000);
  root = mkdtempSync(join(tmpdir(), 'jf-layouts-'));
  ALBUMS.forEach(([album, artist, from, to], index) => {
    const folder = join(root, 'Music', `Album ${index}`);
    mkdirSync(folder, { recursive: true });
    const cover = png(240, from, to);
    for (const track of [1, 2]) {
      const title = track === 1 ? `${album} at Dusk` : `Before ${album}`;
      writeFileSync(join(folder, `${track}.wav`), taggedWav(5 + index, 300 + 20 * index, { title, artist, album, track, year: 2015 + index, cover }));
    }
  });
  context = await browser.newContext({ viewport: { width: 1440, height: 900 } });
  await context.addInitScript(() => {
    delete (window as unknown as { showDirectoryPicker?: unknown }).showDirectoryPicker;
  });
  page = await context.newPage();
  await openApp(page);
  await signInSubsonic(page);
  await page.getByRole('tab', { name: 'Library' }).click();
  const chooser = page.waitForEvent('filechooser');
  await page.getByRole('button', { name: 'Add Folder…' }).click();
  await (await chooser).setFiles(join(root, 'Music'));
  await expect.poll(() => page.evaluate(() => (globalThis as any).jellyfesh.library.stats.tracks), { timeout: 60_000 }).toBe(20);
});

test.afterAll(async () => {
  await context.close();
  rmSync(root, { recursive: true, force: true });
});

const bar = () => page.locator('nav.top-bar');
const rail = () => page.locator('nav.sidebar.rail');
const field = () => page.getByRole('searchbox', { name: 'Search' });
const box = async (locator: ReturnType<Page['locator']>) => (await locator.boundingBox())!;
const change = (part: object) => page.evaluate((part) => (globalThis as any).jellyfesh.settings.update((d: any) => Object.assign(d, part)), part);

async function openLayout() {
  await nav(page, 'Settings').click();
  await page.getByRole('tab', { name: 'Appearance' }).click();
}

/** Pictures of the page as it is, light and dark, at the three widths (or those given). */
async function shoot(name: string, sizes: [number, number][] = [[1440, 900], [820, 1180], [390, 844]]) {
  if (!SHOTS) return;
  const was = page.viewportSize()!;
  for (const [width, height] of sizes) {
    await page.setViewportSize({ width, height });
    for (const appearance of ['light', 'dark']) {
      await change({ appearance });
      await page.waitForTimeout(700);
      await page.screenshot({ path: join(SHOTS, `${name}-${width}-${appearance}.png`), animations: 'disabled' });
    }
  }
  await change({ appearance: 'light' });
  await page.setViewportSize(was);
}

test('Settings › Appearance › Layout tries where the places are; Undo brings the sidebar back', async () => {
  await openLayout();
  const layout = page.getByRole('region', { name: 'Layout' });
  await expect(layout.getByText('Where the places are in a wide window.')).toBeVisible();
  await expect(layout.getByText('Compact shows more of your music at once.')).toBeVisible();
  const navigation = layout.getByRole('radiogroup', { name: 'Navigation' });
  await expect(navigation.getByRole('radio', { name: 'Sidebar' })).toBeChecked();
  if (SHOTS) {
    await layout.scrollIntoViewIfNeeded();
    await shoot('layout-settings', [[1440, 900], [390, 844]]);
  }
  await navigation.getByRole('radio', { name: 'Top Bar' }).check();
  await expect(bar()).toBeVisible();
  await expect(page.locator('nav.sidebar')).toHaveCount(0);
  expect(await page.evaluate(() => (globalThis as any).jellyfesh.trial.snapshot.changes)).toEqual(['Navigation']);
  await navigation.getByRole('radio', { name: 'Icon Rail' }).check();
  await expect(rail()).toBeVisible();
  await expect(bar()).toHaveCount(0);
  await page.getByRole('region', { name: 'Trying a new look.' }).getByRole('button', { name: 'Undo' }).click();
  await expect(rail()).toHaveCount(0);
  await expect(page.locator('nav.sidebar')).toBeVisible();
});

test('the top bar has the mark, the places with their names, the search field, Open Files… and Settings', async () => {
  await openLayout();
  await page.getByRole('radio', { name: 'Top Bar' }).check();
  // The bar that keeps the look stays clear of the top bar as Settings scrolls.
  await page.getByRole('region', { name: 'Mini Player' }).or(page.getByRole('region', { name: 'Language' })).last().scrollIntoViewIfNeeded();
  const trying = await box(page.getByRole('region', { name: 'Trying a new look.' }));
  const at = await box(bar());
  expect(trying.y).toBeGreaterThanOrEqual(at.y + at.height);
  await keepLooks(page);
  expect(at).toEqual({ x: 12, y: 12, width: 1440 - 24, height: 56 });
  await expect(bar().getByRole('button')).toHaveText([...PLACES, 'Sources', '', '']);
  await expect(bar().getByRole('button', { name: 'Open Files…' })).toBeVisible();
  // Settings is a page without a place among them: only its own button is filled.
  await expect(bar().locator('[aria-current="page"]')).toHaveAccessibleName('Settings');
  await nav(page, 'Albums').click();
  await expect(bar().locator('[aria-current="page"]')).toHaveAccessibleName('Albums');
  await expect(page.getByRole('heading', { name: 'Albums', level: 1 })).toBeVisible();
  // The page starts under the bar.
  expect((await box(page.locator(`${SHOWN} .page-title`))).y).toBeGreaterThan(at.y + at.height);
  expect((await box(field().locator('..'))).width).toBe(320);
  const { problems } = await audit(page);
  expect(problems).toEqual([]);
  await nav(page, 'Home').click();
  await shoot('top-bar-home');
});

test('typing in the bar opens Search over the page; Esc clears it, and again goes back', async () => {
  await nav(page, 'Albums').click();
  await page.keyboard.press('Control+f');
  await expect(field()).toBeFocused();
  // The key only puts the focus there.
  await expect(page.getByRole('heading', { name: 'Albums', level: 1 })).toBeVisible();
  await page.keyboard.type('lantern');
  await expect(page.getByRole('heading', { name: 'Search', level: 1 })).toBeVisible();
  // One field, which keeps the focus while the results come.
  await expect(field()).toHaveCount(1);
  await expect(field()).toBeFocused();
  await expect(page.getByRole('button', { name: 'Open Lantern Street' })).toBeVisible();
  // Search is not one of the bar's places: none is filled.
  await expect(bar().locator('[aria-current]')).toHaveCount(0);
  await shoot('top-bar-search');

  // From an album among the results, typing on goes back to them.
  await page.getByRole('button', { name: 'Open Lantern Street' }).click();
  await expect(page.getByRole('heading', { name: 'Lantern Street', level: 1 })).toBeVisible();
  await expect(bar().locator('[aria-current]')).toHaveCount(0);
  await field().click();
  await page.keyboard.press('End');
  await page.keyboard.type(' at');
  await expect(page.getByRole('button', { name: 'Play Lantern Street at Dusk' })).toBeVisible();
  await expect(page.getByRole('heading', { name: 'Search', level: 1 })).toBeVisible();
  // Back otherwise gives the focus to the card that was opened; here the person is typing.
  await page.waitForTimeout(500);
  await expect(field()).toBeFocused();
  await expect(field()).toHaveValue('lantern at');

  await page.keyboard.press('Escape');
  await expect(field()).toHaveValue('');
  await expect(page.getByText('Search Your Music')).toBeVisible();
  await expect(field()).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('heading', { name: 'Albums', level: 1 })).toBeVisible();
  await expect(field()).not.toBeFocused();
  await expect(bar().locator('[aria-current="page"]')).toHaveAccessibleName('Albums');
});

test('Back leaves Search as well, and Esc in the empty field leaves the page alone', async () => {
  await nav(page, 'Songs').click();
  await field().fill('ferries');
  await expect(page.getByRole('heading', { name: 'Search', level: 1 })).toBeVisible();
  await page.goBack();
  await expect(page.getByRole('heading', { name: 'Songs', level: 1 })).toBeVisible();
  // The words stay for the next time; Enter shows their results again.
  await expect(field()).toHaveValue('ferries');
  await field().press('Enter');
  await expect(page.getByRole('button', { name: 'Open Winter Ferries' })).toBeVisible();
  await page.goBack();
  await expect(page.getByRole('heading', { name: 'Songs', level: 1 })).toBeVisible();
  await field().fill('');
  await nav(page, 'Albums').click();
  await page.getByRole('button', { name: 'Open Kite Weather' }).click();
  await expect(page.getByRole('heading', { name: 'Kite Weather', level: 1 })).toBeVisible();
  await field().click();
  await page.keyboard.press('Escape');
  await expect(field()).not.toBeFocused();
  await expect(page.getByRole('heading', { name: 'Kite Weather', level: 1 })).toBeVisible();
  // Now that the field has no focus, Esc goes back as everywhere.
  await page.keyboard.press('Escape');
  await expect(page.getByRole('heading', { name: 'Albums', level: 1 })).toBeVisible();
});

test('as the window narrows the field gives up width, then the names fold away, then the tabs come', async () => {
  const named = () => bar().getByRole('button', { name: 'Favourites' }).locator('.name');
  try {
    let folded = 0;
    let before = Number.POSITIVE_INFINITY;
    for (let width = 1440; width >= 761; width -= 97) {
      await page.setViewportSize({ width, height: 800 });
      // The bar measures its new room, then draws itself for it.
      await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))));
      const names = (await named().count()) > 0;
      const wide = (await box(field().locator('..'))).width;
      expect(wide, `${width}`).toBeGreaterThanOrEqual(199.5);
      expect(wide, `${width}`).toBeLessThanOrEqual(320.5);
      if (names) {
        // Never wider again before the names fold.
        expect(folded, `${width}`).toBe(0);
        expect(wide, `${width}`).toBeLessThanOrEqual(before + 0.5);
        before = wide;
      } else {
        folded += 1;
        await expect(bar().getByRole('button', { name: 'Favourites' })).toHaveAttribute('title', 'Favourites');
      }
      // Nothing spills out of the bar or lies over its neighbour.
      const parts = await bar().locator('.middle .places:not(.copy) button, .field, :scope > button').evaluateAll((all) =>
        all.map((element) => element.getBoundingClientRect()).map(({ left, right }) => ({ left, right })),
      );
      for (let i = 1; i < parts.length; i += 1) expect(parts[i].left, `${width}, part ${i}`).toBeGreaterThanOrEqual(parts[i - 1].right - 0.5);
      expect(parts[parts.length - 1].right).toBeLessThanOrEqual(width - 12);
    }
    expect(folded).toBeGreaterThan(1);
    await page.setViewportSize({ width: 761, height: 800 });
    await expect(bar()).toBeVisible();
    await page.setViewportSize({ width: 760, height: 800 });
    await expect(bar()).toBeHidden();
    await expect(page.locator('nav.tabs')).toBeVisible();
    // Search's page has its own field again.
    await page.locator('nav.tabs').getByRole('button', { name: 'Search' }).click();
    await expect(field()).toBeVisible();
  } finally {
    await page.setViewportSize({ width: 1440, height: 900 });
  }
});

test('longer names and larger text fold them away, and shorter ones bring them back', async () => {
  const names = () => bar().locator('.places:not(.copy) .name').count();
  await nav(page, 'Home').click();
  try {
    // A window that is just wide enough for the names, which depends on the system's font.
    for (let width = 1440; width > 800; width -= 20) {
      await page.setViewportSize({ width, height: 800 });
      await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))));
      if ((await names()) > 0) continue;
      await page.setViewportSize({ width: width + 20, height: 800 });
      break;
    }
    await expect.poll(names).toBe(PLACES.length + 1);
    await page.evaluate(() => document.documentElement.style.setProperty('--jf-text-scale', '1.3'));
    await expect.poll(names).toBe(0);
    await page.evaluate(() => document.documentElement.style.removeProperty('--jf-text-scale'));
    await expect.poll(names).toBe(PLACES.length + 1);
    if (SHOTS) {
      for (const language of ['ja', 'zh-Hans']) {
        await change({ language });
        await page.waitForTimeout(500);
        await page.screenshot({ path: join(SHOTS, `top-bar-${language}.png`) });
      }
      await change({ language: 'en' });
    }
  } finally {
    await page.setViewportSize({ width: 1440, height: 900 });
  }
});

test('the icon rail is the panel 68 px wide, its places circles with their names as tooltips', async () => {
  await openLayout();
  await page.getByRole('radio', { name: 'Icon Rail' }).check();
  await keepLooks(page);
  const at = await box(rail());
  expect([at.x, at.y, at.width, at.height]).toEqual([12, 12, 68, 900 - 24]);
  const buttons = rail().getByRole('button');
  const names = [...PLACES, 'Search', 'Sources', 'Open Files…', 'Settings'];
  await expect(buttons).toHaveCount(names.length);
  for (const [index, name] of names.entries()) {
    await expect(buttons.nth(index)).toHaveAccessibleName(name);
    await expect(buttons.nth(index)).toHaveAttribute('title', name);
    const target = await box(buttons.nth(index));
    expect([target.width, target.height]).toEqual([44, 44]);
  }
  await expect(buttons.last()).toHaveAttribute('aria-current', 'page');
  // The foot is at the panel's foot, and the pages have the room the panel leaves.
  const last = await box(buttons.last());
  expect(at.y + at.height - (last.y + last.height)).toBeCloseTo(20, 0);
  expect((await box(page.locator('main'))).x).toBe(80);
  // Search is a place here, with its own field.
  await page.keyboard.press('Control+f');
  await expect(page.getByRole('heading', { name: 'Search', level: 1 })).toBeVisible();
  await expect(field()).toBeFocused();
  expect((await audit(page)).problems).toEqual([]);

  // In a low window the circles get smaller, and every place still shows.
  await page.setViewportSize({ width: 1000, height: 560 });
  try {
    const low = await box(buttons.first());
    expect(low.width).toBeCloseTo(low.height, 0);
    expect(low.height).toBeGreaterThanOrEqual(36);
    expect(low.height).toBeLessThan(44);
    expect(await rail().evaluate((panel) => panel.scrollHeight - panel.clientHeight)).toBeLessThanOrEqual(0);
  } finally {
    await page.setViewportSize({ width: 1440, height: 900 });
  }
  await nav(page, 'Home').click();
  await shoot('rail-home');
});

test('a compact Home is columns of small rows, at most four high, filled column by column', async () => {
  await openLayout();
  await page.getByRole('radio', { name: 'Compact' }).check();
  await keepLooks(page);
  await nav(page, 'Home').click();
  const added = page.getByRole('list', { name: 'Recently Added' });
  const rows = added.getByRole('listitem');
  await expect(rows.first()).toBeVisible();
  // Ten albums in four columns: three rows.
  await expect(rows).toHaveCount(10);
  const places = await rows.evaluateAll((all) => all.map((row) => row.getBoundingClientRect()).map(({ x, y, width, height }) => ({ x, y, width, height })));
  expect(new Set(places.map((place) => Math.round(place.x))).size).toBe(4);
  expect(new Set(places.map((place) => Math.round(place.y))).size).toBe(3);
  expect(places[1].x).toBe(places[0].x);
  expect(places[1].y).toBeGreaterThan(places[0].y);
  expect(places[3].x).toBeGreaterThan(places[0].x);
  // To a tenth: the page may still be rising to its place.
  for (const place of places) {
    expect(place.width).toBeGreaterThanOrEqual(260);
    expect(place.height).toBeCloseTo(56, 1);
  }
  const cover = await box(rows.first().locator('.art'));
  expect(cover.width).toBeCloseTo(44, 1);
  expect(cover.height).toBeCloseTo(44, 1);
  // The sources' start pages are columns too.
  await expect(page.getByRole('list', { name: 'Subsonic' }).getByRole('button', { name: 'Open Albums' })).toBeVisible();
  expect((await audit(page)).problems).toEqual([]);
});

test('its rows do what the cards do: open, play, and show their menu', async () => {
  const row = page.getByRole('list', { name: 'Recently Added' }).getByRole('listitem').filter({ has: page.getByRole('button', { name: 'Open Copper Season' }) });
  const play = row.getByRole('button', { name: 'Play Copper Season' });
  await page.mouse.move(5, 5);
  await expect(play).toHaveCSS('opacity', '0');
  await row.hover();
  await expect(play).toHaveCSS('opacity', '1');
  await play.click();
  await waitPlaying(page, 'Copper Season at Dusk', 0);
  await expect(page.getByRole('heading', { name: 'Home', level: 1 })).toBeVisible();
  // The same menu as the card's: by a right-click and by More.
  await row.getByRole('button', { name: 'Open Copper Season' }).click({ button: 'right' });
  const menu = page.locator('[role="menu"]:popover-open');
  await expect(menu).toBeVisible();
  await expect(menu.getByRole('menuitem')).toContainText(['Play', 'Shuffle', 'Play Next', 'Play Last']);
  await page.keyboard.press('Escape');
  await expect(menu).toBeHidden();
  await row.getByRole('button', { name: 'Open Copper Season' }).click();
  await expect(page.getByRole('heading', { name: 'Copper Season', level: 1 })).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(row.getByRole('button', { name: 'Open Copper Season' })).toBeFocused();

  // A song's row plays the section from there, has its length, and shows that it plays.
  await expect
    .poll(() => page.evaluate(() => (globalThis as any).jellyfesh.collections.recentlyPlayed(1).length), { timeout: 20_000 })
    .toBe(1);
  const song = page.getByRole('list', { name: 'Recently Played' }).getByRole('button', { name: 'Play Copper Season at Dusk' });
  await expect(song.locator('.length')).toHaveText('0:09');
  await song.click();
  await waitPlaying(page, 'Copper Season at Dusk', 0);
  await expect(song).toHaveAttribute('aria-current', 'true');
  await page.evaluate(() => (globalThis as any).jellyfesh.player.pause());
  await page.mouse.move(5, 5);
  await shoot('home-compact');
});

test('phones keep their tabs, and a compact Home has one column there', async () => {
  await page.setViewportSize({ width: 390, height: 844 });
  try {
    await expect(page.locator('nav.tabs')).toBeVisible();
    await expect(rail()).toBeHidden();
    const rows = page.getByRole('list', { name: 'Recently Added' }).getByRole('listitem');
    await expect(rows).toHaveCount(4);
    const xs = await rows.evaluateAll((all) => all.map((row) => row.getBoundingClientRect().x));
    expect(new Set(xs).size).toBe(1);
  } finally {
    await page.setViewportSize({ width: 1440, height: 900 });
  }
});

test('the layouts are kept for the next visit', async () => {
  await page.reload();
  await expect(rail()).toBeVisible();
  await expect(page.getByRole('list', { name: 'Recently Added' })).toBeVisible();
  await change({ navigation: 'sidebar', home_layout: 'shelves' });
  await expect(page.locator('nav.sidebar:not(.rail)')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Open Copper Season' })).toBeVisible();
});
