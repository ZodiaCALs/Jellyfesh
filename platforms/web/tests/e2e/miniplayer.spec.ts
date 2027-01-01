// The mini player's layouts and sizes (ADR-0049; docs/ui.md, "The mini player"): its Document
// Picture-in-Picture window asks the browser for the core's size, draws every part as the core says for
// the size it has, and saves a size the person drags it to as Custom. Layout, Size and Show Lyrics Line
// are in Settings and in the window's own menu. Headless Chromium gives each window the size the test
// says, so the test plays the browser's part: it reads what the page asked for and answers it.
//
// With JF_SHOTS=<folder>, it keeps a picture of every layout and size there, light and dark.

import { join } from 'node:path';
import { type BrowserContext, expect, type Locator, type Page, test } from '@playwright/test';
import { nav, openAlbum, openApp, signInSubsonic, waitPlaying } from './helpers';
import { audit } from './shapes';

test.describe.configure({ mode: 'serial' });

const SHOTS = process.env.JF_SHOTS;
type Layout = 'card' | 'cover' | 'bar';
type Size = 'small' | 'medium' | 'large';
const SIZES: Record<Layout, Record<Size, [number, number]>> = {
  card: { small: [288, 100], medium: [340, 122], large: [424, 152] },
  cover: { small: [168, 168], medium: [224, 224], large: [320, 320] },
  bar: { small: [320, 44], medium: [400, 52], large: [520, 64] },
};
const LINE = /Morning folds the harbour into light|Every rope and mast remembers night|Slow tide, carry me/;

let context: BrowserContext;
let page: Page;

test.beforeAll(async ({ browser }) => {
  context = await browser.newContext({ viewport: { width: 1280, height: 800 } });
  // What the page asks of the browser: a window of a size, and later another size for it.
  await context.addInitScript(() => {
    const pip = (window as any).documentPictureInPicture;
    if (!pip) return;
    const request = pip.requestWindow.bind(pip);
    pip.requestWindow = async (options: { width: number; height: number }) => {
      (window as any).askedFor = options;
      const win = await request(options);
      win.resizeBy = (x: number, y: number) => {
        (window as any).askedFor = { width: win.innerWidth + x, height: win.innerHeight + y };
      };
      return win;
    };
  });
  page = await context.newPage();
  await openApp(page);
  await signInSubsonic(page);
  await openAlbum(page, 'Subsonic', 'Slow Tide');
  await page.getByRole('button', { name: 'Play Morning Harbour' }).click();
  await waitPlaying(page, 'Morning Harbour', 600);
  await page.evaluate(() => (globalThis as any).jellyfesh.player.pause());
});

test.afterAll(async () => {
  await context.close();
});

const askedFor = () => page.evaluate(() => (window as any).askedFor as { width: number; height: number; preferInitialWindowPlacement?: boolean });
const setting = () => page.evaluate(() => (globalThis as any).jellyfesh.settings.value.mini_player);
const change = (part: object) =>
  page.evaluate((part) => (globalThis as any).jellyfesh.settings.update((d: any) => Object.assign(d.mini_player, part)), part);

/** Opens the mini player as the browser would: with the size it was asked for. */
async function openMini(): Promise<Page> {
  const opened = context.waitForEvent('page');
  await page.getByRole('region', { name: 'Now Playing' }).getByRole('button', { name: 'Open Mini Player' }).click();
  const mini = await opened;
  await expect(mini.getByRole('button', { name: 'Close Mini Player' })).toBeVisible();
  const { width, height } = await askedFor();
  await mini.setViewportSize({ width, height });
  return mini;
}

/** The browser gives the window the size the page asks for. */
async function answer(mini: Page): Promise<[number, number]> {
  const { width, height } = await askedFor();
  await mini.setViewportSize({ width, height });
  return [width, height];
}

const box = async (mini: Page, selector: string) => (await mini.locator(selector).boundingBox())!;

/** Clicks what closes the window: the answer to the click may be lost with it. */
async function clickToClose(mini: Page, button: Locator) {
  const closed = mini.waitForEvent('close');
  await button.click().catch((error) => {
    if (!mini.isClosed()) throw error;
  });
  await closed;
}

test('opens as the card, each part as large as the core says', async () => {
  const mini = await openMini();
  expect(await askedFor()).toEqual({ width: 340, height: 122 });
  const says = await page.evaluate(() => (globalThis as any).jellyfesh.look.value.mini_window as Record<string, number>);
  const { padding, cover } = says;
  expect([padding, cover]).toEqual([14, 84]);
  await expect.poll(() => box(mini, '.cover')).toEqual({ x: padding, y: padding, width: cover, height: cover });
  const play = await box(mini, '.play-button');
  expect([play.width, play.height]).toEqual([says.play, says.play]);
  // The lines at the cover's top, the buttons at its foot.
  expect((await box(mini, '.title')).y).toBe(padding);
  expect(play.y + play.height).toBe(padding + cover);
  for (const name of ['Previous', 'Next']) {
    const skip = (await mini.getByRole('button', { name }).boundingBox())!;
    expect([skip.width, skip.height]).toEqual([says.skip, says.skip]);
  }
  const close = (await mini.getByRole('button', { name: 'Close Mini Player' }).boundingBox())!;
  expect([close.width, close.height]).toEqual([says.close, says.close]);
  await expect(mini.locator('.title')).toHaveText('Morning Harbour');
  await expect(mini.locator('.artist')).toHaveText('Glass Harbour');
  await expect(mini.locator('.lyric')).toContainText(LINE);
  expect((await audit(page)).problems).toEqual([]);
  await clickToClose(mini, mini.getByRole('button', { name: 'Close Mini Player' }));
  await expect.poll(() => page.evaluate(() => (globalThis as any).jellyfesh.miniPlayer.shown)).toBe(false);
});

test('the window follows the page’s styles, and is never without the ones it has', async () => {
  const mini = await openMini();
  const title = () => mini.locator('.title').evaluate((title) => getComputedStyle(title).textIndent);
  const links = () => mini.evaluate(() => [...document.head.querySelectorAll('link')].map((link) => Boolean((link as any).first)));
  await mini.evaluate(() => document.head.querySelectorAll('link').forEach((link) => ((link as any).first = true)));
  const first = await links();
  expect(first.length).toBeGreaterThan(0);
  // As the theme is with every song: a style element that comes, is written again and goes. The sheets that were
  // there are not put in anew for it, which would leave the window bare until they have loaded.
  await page.evaluate(() => document.head.append(Object.assign(document.createElement('style'), { id: 'try', textContent: '.title { text-indent: 3px }' })));
  await expect.poll(title).toBe('3px');
  await page.evaluate(() => (document.getElementById('try')!.textContent = '.title { text-indent: 5px }'));
  await expect.poll(title).toBe('5px');
  await page.evaluate(() => document.getElementById('try')!.remove());
  await expect.poll(title).toBe('0px');
  expect(await links()).toEqual(first);
  await clickToClose(mini, mini.getByRole('button', { name: 'Close Mini Player' }));
});

test('Settings choose its layout and size, and the window follows at once', async () => {
  const mini = await openMini();
  await nav(page, 'Settings').click();
  await page.getByRole('tab', { name: 'Appearance' }).click();
  const group = page.getByRole('region', { name: 'Mini Player' });
  await expect(group.getByText('Drag the mini player’s edge for any other size.')).toBeVisible();
  const layouts = group.getByRole('radiogroup', { name: 'Layout' });
  const sizes = group.getByRole('radiogroup', { name: 'Size', exact: true });
  await expect(layouts.getByRole('radio', { name: 'Card' })).toBeChecked();
  await expect(sizes.getByRole('radio')).toHaveCount(3);
  if (SHOTS) {
    await group.scrollIntoViewIfNeeded();
    for (const appearance of ['light', 'dark']) {
      await page.evaluate((appearance) => (globalThis as any).jellyfesh.settings.update((d: any) => (d.appearance = appearance)), appearance);
      await page.waitForTimeout(700);
      await group.screenshot({ path: join(SHOTS, `mini-settings-${appearance}.png`) });
    }
    await page.evaluate(() => (globalThis as any).jellyfesh.settings.update((d: any) => (d.appearance = 'light')));
  }

  await layouts.getByRole('radio', { name: 'Bar' }).check();
  // Applied at once: not one of the looks that are tried.
  await expect(page.getByRole('region', { name: 'Trying a new look.' })).toBeHidden();
  expect(await answer(mini)).toEqual([400, 52]);
  await expect.poll(() => box(mini, '.cover')).toEqual({ x: 6, y: 6, width: 40, height: 40 });
  await sizes.getByRole('radio', { name: 'Large' }).check();
  expect(await answer(mini)).toEqual([520, 64]);
  await layouts.getByRole('radio', { name: 'Cover' }).check();
  expect(await answer(mini)).toEqual([320, 320]);
  await expect.poll(() => box(mini, '.cover')).toEqual({ x: 0, y: 0, width: 320, height: 320 });
  await group.getByRole('switch', { name: 'Show Lyrics Line' }).uncheck();
  await layouts.getByRole('radio', { name: 'Card' }).check();
  await sizes.getByRole('radio', { name: 'Medium' }).check();
  await answer(mini);
  await expect(mini.locator('.lyric')).toHaveCount(0);
  await group.getByRole('switch', { name: 'Show Lyrics Line' }).check();
  await expect(mini.locator('.lyric')).toContainText(LINE);
  await mini.close();
});

test('the Cover layout shows its lines and buttons while the pointer or the keyboard is there', async () => {
  await change({ layout: 'cover', size: 'medium' });
  const mini = await openMini();
  expect(await askedFor()).toMatchObject({ width: 224, height: 224 });
  const over = mini.locator('.over');
  await mini.mouse.move(300, 300);
  await expect(over).toHaveCSS('opacity', '0');
  // Close always shows.
  await expect(mini.getByRole('button', { name: 'Close Mini Player' })).toBeVisible();
  await mini.mouse.move(112, 60);
  await expect(over).toHaveCSS('opacity', '1');
  await expect(over.locator('.title')).toHaveText('Morning Harbour');
  await mini.mouse.move(300, 300);
  await expect(over).toHaveCSS('opacity', '0');
  await mini.keyboard.press('Tab');
  await expect(mini.getByRole('button', { name: 'Previous' })).toBeFocused();
  await expect(over).toHaveCSS('opacity', '1');
  // A double click on the cover brings the page's window to the front.
  await page.evaluate(() => {
    (window as any).fronted = 0;
    window.focus = () => void ((window as any).fronted += 1);
  });
  await mini.mouse.click(112, 40);
  expect(await page.evaluate(() => (window as any).fronted)).toBe(0);
  await mini.mouse.dblclick(112, 40);
  expect(await page.evaluate(() => (window as any).fronted)).toBe(1);
  await mini.close();
  // In the others a click does.
  await change({ layout: 'card' });
  const card = await openMini();
  await card.getByRole('button', { name: 'Open Jellyfesh' }).click();
  expect(await page.evaluate(() => (window as any).fronted)).toBe(2);
  await card.close();
});

test('its own menu has the layouts and sizes with their checks, Show Lyrics Line, Open Jellyfesh and Close', async () => {
  const mini = await openMini();
  await mini.locator('.title').click({ button: 'right' });
  const menu = mini.getByRole('menu', { name: 'Mini Player' });
  await expect(menu).toBeVisible();
  await expect(menu.getByRole('group', { name: 'Layout' }).getByRole('menuitemradio')).toHaveText(['Card', 'Cover', 'Bar']);
  await expect(menu.getByRole('group', { name: 'Size' }).getByRole('menuitemradio')).toHaveText(['Small', 'Medium', 'Large']);
  await expect(menu.getByRole('menuitemradio', { name: 'Card' })).toHaveAttribute('aria-checked', 'true');
  await expect(menu.getByRole('menuitemradio', { name: 'Medium' })).toHaveAttribute('aria-checked', 'true');
  await expect(menu.getByRole('menuitemcheckbox', { name: 'Show Lyrics Line' })).toHaveAttribute('aria-checked', 'true');
  await expect(menu.getByRole('menuitem')).toHaveText(['Open Jellyfesh', 'Close Mini Player']);
  expect((await audit(page)).problems).toEqual([]);
  if (SHOTS) {
    await mini.waitForTimeout(300);
    await mini.screenshot({ path: join(SHOTS, 'mini-menu-card.png') });
  }

  // The keyboard: the choice in use has the focus, the arrows move, Esc closes and gives the focus back.
  await expect(menu.getByRole('menuitemradio', { name: 'Card' })).toBeFocused();
  await mini.keyboard.press('ArrowRight');
  await expect(menu.getByRole('menuitemradio', { name: 'Cover' })).toBeFocused();
  await mini.keyboard.press('End');
  await expect(menu.getByRole('menuitem', { name: 'Close Mini Player' })).toBeFocused();
  await mini.keyboard.press('Escape');
  await expect(menu).toBeHidden();
  await mini.getByRole('button', { name: 'Next' }).focus();
  await mini.keyboard.press('Shift+F10');
  await expect(menu).toBeVisible();
  await mini.keyboard.press('Escape');
  await expect(mini.getByRole('button', { name: 'Next' })).toBeFocused();

  // A choice applies at once and closes it.
  await mini.locator('.title').click({ button: 'right' });
  await menu.getByRole('menuitemradio', { name: 'Bar' }).click();
  await expect(menu).toBeHidden();
  expect(await answer(mini)).toEqual([400, 52]);
  expect(await setting()).toMatchObject({ layout: 'bar', size: 'medium' });
  // A window as low as a bar has the menu in one row, which scrolls sideways to every entry.
  await mini.locator('.title').click({ button: 'right' });
  if (SHOTS) {
    await mini.waitForTimeout(300);
    await mini.screenshot({ path: join(SHOTS, 'mini-menu-bar.png') });
  }
  await mini.keyboard.press('End');
  const last = menu.getByRole('menuitem', { name: 'Close Mini Player' });
  await expect(last).toBeFocused();
  await expect(last).toBeInViewport({ ratio: 1 });
  await clickToClose(mini, last);
  await change({ layout: 'card' });
});

test('a size the person drags it to is kept as Custom', async () => {
  const mini = await openMini();
  // The browser's own answer to the request is long over.
  await page.waitForTimeout(1100);
  await mini.setViewportSize({ width: 400, height: 140 });
  await mini.setViewportSize({ width: 460, height: 170 });
  // Every part follows while it is dragged.
  await expect.poll(async () => (await box(mini, '.mini')).width).toBe(460);
  await expect.poll(async () => (await setting()).size).toBe('custom');
  expect(await setting()).toMatchObject({ layout: 'card', width: 460, height: 170 });
  await nav(page, 'Settings').click();
  await page.getByRole('tab', { name: 'Appearance' }).click();
  const sizes = page.getByRole('radiogroup', { name: 'Size', exact: true });
  await expect(sizes.getByRole('radio', { name: 'Custom' })).toBeChecked();
  await mini.close();
  // The next window has it; another size chosen meanwhile counts more than the browser's memory.
  const again = await openMini();
  expect(await askedFor()).toEqual({ width: 460, height: 170 });
  await again.close();
  await sizes.getByRole('radio', { name: 'Small' }).check();
  await expect(sizes.getByRole('radio')).toHaveCount(3);
  const small = await openMini();
  expect(await askedFor()).toEqual({ width: 288, height: 100, preferInitialWindowPlacement: true });
  await small.close();
});

test('in every layout and size, with larger text and in other languages, nothing is cut or covered', async () => {
  test.setTimeout(240_000);
  const mini = await openMini();
  /** Which parts leave the window, are cut in height, or lie on another part. */
  const faults = () =>
    mini.evaluate(() => {
      const found: string[] = [];
      const frame = document.querySelector('.mini')!.getBoundingClientRect();
      const parts = [...document.querySelectorAll<HTMLElement>('.cover, .title, .second, .lyric, .icon-button, .play-button')].filter(
        (part) => part.checkVisibility() && part.getBoundingClientRect().width > 0,
      );
      /** What is seen of a part: a line's words, a round button's icon, else all of it. */
      const drawn = (part: HTMLElement) => {
        const box = part.getBoundingClientRect();
        if (part.matches('.icon-button')) return part.querySelector('svg')!.getBoundingClientRect();
        if (!part.matches('p')) return box;
        const words = document.createRange();
        words.selectNodeContents(part);
        const { left, right } = words.getBoundingClientRect();
        const end = box.right - Number.parseFloat(getComputedStyle(part).paddingRight);
        return new DOMRect(left, box.top, Math.min(right, end) - left, box.height);
      };
      const boxes = parts.map((part) => ({ part, name: `${part.className.replace(/svelte-\S+/g, '').trim()} “${part.textContent!.trim().slice(0, 20)}”`, box: drawn(part) }));
      for (const { part, name, box } of boxes) {
        if (box.left < frame.left - 0.5 || box.top < frame.top - 0.5 || box.right > frame.right + 0.5 || box.bottom > frame.bottom + 0.5)
          found.push(`${name} leaves the window`);
        if (part.matches('p') && part.scrollHeight > part.clientHeight + 2) found.push(`${name} is cut`);
        for (const other of boxes) {
          if (other.part === part || other.part.contains(part) || part.contains(other.part)) continue;
          if (document.querySelector('.cover-layout') && (part.matches('.cover') || other.part.matches('.cover'))) continue;
          const [a, b] = [box, other.box];
          const x = Math.min(a.right, b.right) - Math.max(a.left, b.left);
          const y = Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top);
          if (x > 1 && y > 1) found.push(`${name} lies on ${other.name}`);
        }
      }
      return [...new Set(found)];
    });
  const problems: string[] = [];
  const look = async (name: string, width: number, height: number, picture = false) => {
    await mini.setViewportSize({ width, height });
    await mini.mouse.move(width / 2, height / 2);
    await mini.waitForTimeout(60);
    for (const fault of await faults()) problems.push(`${name} at ${width} × ${height}: ${fault}`);
    if (!picture || !SHOTS) return;
    for (const appearance of ['light', 'dark']) {
      await page.evaluate((appearance) => (globalThis as any).jellyfesh.settings.update((d: any) => (d.appearance = appearance)), appearance);
      await mini.waitForTimeout(700);
      await mini.screenshot({ path: join(SHOTS, `mini-${name}-${appearance}.png`) });
    }
    await page.evaluate(() => (globalThis as any).jellyfesh.settings.update((d: any) => (d.appearance = 'light')));
  };
  /** A look with text this large, as Customize gives one (null: the page's own look again). */
  const text = (scale: number | null) =>
    page.evaluate((scale) => {
      const app = (globalThis as any).jellyfesh;
      const inputs = JSON.stringify({ mini_player: app.settings.value.mini_player });
      if (scale === null) app.look.resolve();
      else app.look.set(JSON.parse(app.jf.resolve_look(JSON.stringify({ text_scale: scale }), 'org.example.large', inputs)));
    }, scale);
  for (const [layout, sizes] of Object.entries(SIZES) as [Layout, Record<Size, [number, number]>][]) {
    for (const [size, [width, height]] of Object.entries(sizes)) {
      await change({ layout, size });
      await look(`${layout}-${size}`, width, height, true);
      await text(1.3);
      await look(`${layout}-${size}-large-text`, width, height);
      await text(null);
    }
    // The smallest and the largest it can be dragged to.
    const limits = await page.evaluate(() => (globalThis as any).jellyfesh.look.value.mini_window.limits);
    await look(`${layout}-smallest`, limits.min_width, limits.min_height);
    await look(`${layout}-largest`, limits.max_width, limits.max_height);
  }
  await change({ layout: 'card', size: 'small', show_lyrics_line: true });
  for (const language of ['ja', 'zh-Hant']) {
    await page.evaluate((language) => (globalThis as any).jellyfesh.settings.update((d: any) => (d.language = language)), language);
    await expect(mini.getByRole('button', { name: 'Close Mini Player' })).toHaveCount(0);
    await look(`card-small-${language}`, 288, 100);
    await mini.locator('.title').click({ button: 'right' });
    await expect(mini.getByRole('menu')).toBeVisible();
    if (SHOTS) {
      await mini.waitForTimeout(300);
      await mini.screenshot({ path: join(SHOTS, `mini-menu-${language}.png`) });
    }
    await mini.keyboard.press('Escape');
  }
  await page.evaluate(() => (globalThis as any).jellyfesh.settings.update((d: any) => (d.language = 'en')));
  expect(problems).toEqual([]);
  await mini.close();
});
