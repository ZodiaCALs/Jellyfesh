// Shortcut keys in Jellyfesh Web (docs/shortcut-keys.md, ADR-0052): Customize's settings have a row for
// every command the page has; a key recorded there works in the whole page at once while it is tried,
// Undo takes it back, and Keep keeps it for the next visit (with Pro: the mock code list, as
// trial.spec.ts). A key in use asks first, one the command cannot have says why, and while a row listens
// no other key of the page works. Settings › About lists the keys there are now. The song is the mock
// Subsonic server's.
//
// With JF_SHOTS=<folder>, it keeps pictures of the rows there.

import { join } from 'node:path';
import { expect, type Page, test } from '@playwright/test';
import { TEST_CODE } from '../mock/procodes.mjs';
import { nav, openAlbum, openApp, settled, signInSubsonic, snapshot, sourceCard, waitPlaying } from './helpers';
import { audit } from './shapes';

const LIST = 'http://127.0.0.1:4650';
const SHOTS = process.env.JF_SHOTS;

test.describe.configure({ mode: 'serial' });

let page: Page;

test.beforeAll(async ({ browser }) => {
  const response = await fetch(`${LIST}/__mock/pro-codes`, {
    method: 'POST',
    body: JSON.stringify({ codes: [TEST_CODE], check_at_launch: true, status: 200 }),
  });
  expect(response.status).toBe(204);
  page = await browser.newPage({ viewport: { width: 1280, height: 900 } });
  await openApp(page);
  // Signing in accepts the unofficial plugins, Customize among them in a build with unsigned packages.
  await signInSubsonic(page);
  await openAlbum(page, 'Subsonic', 'Slow Tide');
  await page.getByRole('button', { name: 'Play Still Water' }).click();
  await waitPlaying(page, 'Still Water', 0);
  await page.evaluate(() => (globalThis as any).jellyfesh.player.pause());
});

test.afterAll(async () => {
  await page.close();
});

const sheet = () => page.getByRole('dialog', { name: 'Customize' });
const bar = () => sheet().getByRole('region', { name: 'Trying a new look.' });
const row = (command: string) => sheet().locator(`[data-command="${command}"]`);
const key = (command: string) => row(command).locator('.key');
const caps = (command: string) => row(command).locator('kbd').allTextContents();
/** The keys the page has for a command now, as they are stored. */
const keysOf = (command: string) =>
  page.evaluate((command) => {
    const shortcuts = (globalThis as any).jellyfesh.look.value.shortcuts as { command: string; chords: { text: string }[] }[];
    return shortcuts.find((shortcut) => shortcut.command === command)!.chords.map((chord) => chord.text);
  }, command);
/** Whether the song playing is a favourite. */
const liked = () =>
  page.evaluate(() => {
    const app = (globalThis as any).jellyfesh;
    const { plugin, item } = app.player.sourceItem(app.player.current);
    return app.collections.isFavorite(plugin.id, item.id) as boolean;
  });

async function openCustomize() {
  await nav(page, 'Settings').click();
  await page.getByRole('tab', { name: 'Extensions' }).click();
  await sourceCard(page, 'Customize').getByRole('button', { name: 'Settings', exact: true }).click();
  await expect(sheet()).toBeVisible();
}

async function shoot(name: string, command: string) {
  if (!SHOTS) return;
  await row(command).scrollIntoViewIfNeeded();
  for (const appearance of ['light', 'dark']) {
    await page.evaluate((appearance) => (globalThis as any).jellyfesh.settings.update((d: any) => (d.appearance = appearance)), appearance);
    await page.waitForTimeout(600);
    await page.screenshot({ path: join(SHOTS, `shortcuts-${name}-${appearance}.png`) });
  }
  await page.evaluate(() => (globalThis as any).jellyfesh.settings.update((d: any) => (d.appearance = 'light')));
}

test('Customize has a row for every command the page has, with its keys or No Key', async () => {
  await openCustomize();
  await expect(sheet().getByRole('heading', { name: 'Shortcut Keys' })).toBeVisible();
  await expect(sheet().locator('[data-command]')).toHaveCount(30);
  await expect(row('downloads')).toHaveCount(0);
  // None of them is the field for its text that an app without shortcut keys would show.
  await expect(sheet().locator('input[type="text"], textarea')).toHaveCount(0);
  expect(await caps('play_pause')).toEqual(['Space']);
  expect(await caps('shuffle')).toEqual(['Ctrl', 'S']);
  await expect(key('like')).toHaveText('No Key');
  await expect(row('like').getByText('Use Default')).toHaveCount(0);
  await expect(key('shuffle')).toHaveAccessibleName('Shuffle Ctrl S');
  await expect(key('shuffle')).toHaveAccessibleDescription('Changes the shortcut key.');
  expect((await audit(page)).problems).toEqual([]);
  await shoot('rest', 'shuffle');
});

test('a key is recorded, works in the whole page at once, and Undo takes it back', async () => {
  await key('like').click();
  await expect(key('like')).toHaveText('Press the keys…');
  await expect(row('like')).toContainText('Esc cancels, Backspace removes the key.');
  await shoot('listening', 'like');
  // Keys that are only held with others change nothing.
  await page.keyboard.down('Control');
  await expect(key('like')).toHaveText('Press the keys…');
  await page.keyboard.press('Shift+K');
  await page.keyboard.up('Control');
  expect(await caps('like')).toEqual(['Ctrl', 'Shift', 'K']);
  await expect(key('like')).toBeFocused();
  await expect(row('like').getByRole('button', { name: 'Use Default' })).toBeVisible();
  await expect(bar()).toBeVisible();
  await expect.poll(() => keysOf('like')).toEqual(['Ctrl+Shift+K']);
  expect(await liked()).toBe(false);
  await page.keyboard.press('Control+Shift+K');
  await expect.poll(liked).toBe(true);
  await page.keyboard.press('Control+Shift+K');
  await expect.poll(liked).toBe(false);
  await shoot('recorded', 'like');

  await bar().getByRole('button', { name: 'Undo' }).click();
  await expect(bar()).toBeHidden();
  await expect(key('like')).toHaveText('No Key');
  await expect.poll(() => keysOf('like')).toEqual([]);
  await page.keyboard.press('Control+Shift+K');
  expect(await liked()).toBe(false);
});

test('a key another command has asks first: Cancel leaves it, Replace takes it', async () => {
  const shuffled = () => page.evaluate(() => (globalThis as any).jellyfesh.player.queue.shuffle as boolean);
  const before = await shuffled();
  await key('like').click();
  await page.keyboard.press('Control+s');
  await expect(row('like')).toContainText('Ctrl+S is used for Shuffle.');
  await shoot('in-use', 'like');
  // Nothing happened yet: the key was the row's, and nobody has changed.
  expect(await shuffled()).toBe(before);
  await row('like').getByRole('button', { name: 'Cancel' }).click();
  await expect(row('like')).not.toContainText('is used for');
  await expect(key('like')).toHaveText('No Key');
  await expect(bar()).toBeHidden();
  // The buttons are gone, and the row's key has the focus.
  await expect(key('like')).toBeFocused();

  await key('like').click();
  await page.keyboard.press('Control+s');
  await row('like').getByRole('button', { name: 'Replace' }).click();
  expect(await caps('like')).toEqual(['Ctrl', 'S']);
  await expect(key('like')).toBeFocused();
  await expect(key('shuffle')).toHaveText('No Key');
  await expect.poll(() => keysOf('shuffle')).toEqual([]);
  // The default comes back as soon as the key is free again.
  await row('like').getByRole('button', { name: 'Use Default' }).click();
  await expect(key('like')).toHaveText('No Key');
  await expect(key('like')).toBeFocused();
  expect(await caps('shuffle')).toEqual(['Ctrl', 'S']);
  await expect(bar()).toBeHidden();
});

test('a key the command cannot have says why, and the row goes on listening', async () => {
  await key('like').click();
  await page.keyboard.press('Control+w');
  await expect(row('like')).toContainText('Your browser uses Ctrl+W.');
  await expect(key('like')).toHaveText('Press the keys…');
  await page.keyboard.press('Tab');
  await expect(row('like')).toContainText('Tab is for moving around in Jellyfesh.');
  await page.keyboard.press('Control+c');
  await expect(row('like')).toContainText('Ctrl+C is for editing text.');
  await shoot('refused', 'like');
  await page.keyboard.press('Escape');
  // Esc was the row's: the sheet is still there.
  await expect(sheet()).toBeVisible();
  await expect(key('like')).toHaveText('No Key');
  await expect(row('like')).not.toContainText('Ctrl+C');
});

test('while a row listens no other key works, and a click elsewhere stops it', async () => {
  const playing = async () => (await snapshot(page)).playing;
  expect(await playing()).toBe(false);
  await key('like').click();
  await page.keyboard.press('Space');
  await expect(row('like')).toContainText('Space is used for Play or Pause.');
  expect(await playing()).toBe(false);
  await row('like').getByRole('button', { name: 'Cancel' }).click();
  // Only one row listens at a time.
  await key('like').click();
  await key('stop').click();
  await expect(key('like')).toHaveText('No Key');
  await expect(key('stop')).toHaveText('Press the keys…');
  await row('mute').locator('.help').click();
  await expect(key('stop')).toHaveText('No Key');
  // Another window gets the focus.
  await key('stop').click();
  await page.evaluate(() => window.dispatchEvent(new Event('blur')));
  await expect(key('stop')).toHaveText('No Key');
  // The keyboard starts it, too, and the key that starts it is not taken for one.
  await key('stop').focus();
  await page.keyboard.press('Enter');
  await expect(key('stop')).toHaveText('Press the keys…');
  await page.keyboard.press('Escape');
  await page.keyboard.press('Space');
  await expect(key('stop')).toHaveText('Press the keys…');
  await page.keyboard.press('Control+Period');
  expect(await caps('stop')).toEqual(['Ctrl', '.']);
  // Backspace removes a key; a command without one of its own has none again.
  await key('shuffle').click();
  await page.keyboard.press('Backspace');
  await expect(key('shuffle')).toHaveText('No Key');
  await expect.poll(() => keysOf('shuffle')).toEqual([]);
  await bar().getByRole('button', { name: 'Undo' }).click();
  expect(await caps('shuffle')).toEqual(['Ctrl', 'S']);
});

test('Keep needs Pro, and then the keys stay for the next visit; About lists them', async () => {
  await key('albums').click();
  await page.keyboard.press('Control+Shift+a');
  await key('play_pause').click();
  await page.keyboard.press('F2');
  await expect(bar()).toContainText('Keeping it needs Jellyfesh Pro.');
  // Tried without Pro it works all the same.
  await expect.poll(() => keysOf('play_pause')).toEqual(['F2']);
  await bar().getByRole('button', { name: 'Keep' }).click();
  await page.getByRole('dialog', { name: 'Jellyfesh Pro' }).getByRole('button', { name: 'Enter Code…' }).click();
  const code = page.getByRole('dialog', { name: 'Enter Code' });
  await code.getByLabel('Code').fill(TEST_CODE);
  await code.getByRole('button', { name: 'Activate' }).click();
  await expect(code).toBeHidden();
  await expect.poll(() => page.evaluate(() => (globalThis as any).jellyfesh.trial.snapshot.active)).toBe(false);

  await page.reload();
  await expect(page.getByRole('navigation', { name: 'Library sections' }).first()).toBeVisible();
  await expect.poll(() => keysOf('play_pause')).toEqual(['F2']);
  await page.keyboard.press('Control+Shift+a');
  await expect(page.getByRole('heading', { name: 'Albums', level: 1 })).toBeVisible();
  await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
  await page.keyboard.press('F2');
  await waitPlaying(page, 'Still Water', 0);
  // The old key is nobody's now.
  await page.keyboard.press('Space');
  await page.waitForTimeout(200);
  expect((await snapshot(page)).playing).toBe(true);
  await page.keyboard.press('F2');
  await expect.poll(async () => (await snapshot(page)).playing).toBe(false);

  await nav(page, 'Settings').click();
  await page.getByRole('tab', { name: 'About' }).click();
  const about = page.getByRole('region', { name: 'Keyboard Shortcuts' });
  const listed = await about.locator('dt').evaluateAll((all) =>
    all.map((term) => [[...term.querySelectorAll('kbd')].map((cap) => cap.textContent).join('+'), term.nextElementSibling!.textContent]),
  );
  expect(listed).toContainEqual(['F2', 'Play or Pause']);
  expect(listed).toContainEqual(['Ctrl+Shift+A', 'Albums']);
  expect(listed).toContainEqual(['Ctrl+M', 'Open Mini Player']);
  expect(listed.some(([keys]) => keys === '')).toBe(false);
  expect(listed.some(([, name]) => name === 'Mute')).toBe(false);
  if (SHOTS) await about.screenshot({ path: join(SHOTS, 'shortcuts-about.png') });
});

test('on a phone’s width and in another language the rows have their keys under the words', async () => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.evaluate(() => (globalThis as any).jellyfesh.settings.update((d: any) => (d.language = 'ja')));
  try {
    await page.evaluate(() => (globalThis as any).jellyfesh.nav.openSettings('extensions'));
    await page.locator('li.source', { has: page.getByRole('heading', { name: /Customize|カスタマイズ/ }) }).getByRole('button', { name: '設定', exact: true }).click();
    const dialog = page.locator('dialog[open]');
    const shuffle = dialog.locator('[data-command="shuffle"]');
    await expect(shuffle).toContainText('シャッフル');
    // (Once the sheet has come up: both are measured one after the other.)
    await settled(page);
    const [words, keys] = [(await shuffle.locator('.text').boundingBox())!, (await shuffle.locator('.key').boundingBox())!];
    expect(keys.y).toBeGreaterThanOrEqual(words.y + words.height);
    expect(await dialog.evaluate((element) => element.scrollWidth <= element.clientWidth)).toBe(true);
    // Only what is in the sheet scrolls, not the sheet with its title.
    expect(await dialog.evaluate((element) => element.scrollHeight <= element.clientHeight)).toBe(true);
    await shuffle.locator('.key').click();
    await expect(shuffle.locator('.key')).toHaveText('キーを押してください…');
    if (SHOTS) {
      await shuffle.scrollIntoViewIfNeeded();
      await page.screenshot({ path: join(SHOTS, 'shortcuts-phone-ja.png') });
    }
    await page.keyboard.press('Escape');
  } finally {
    await page.evaluate(() => (globalThis as any).jellyfesh.settings.update((d: any) => (d.language = 'en')));
    await page.setViewportSize({ width: 1280, height: 900 });
  }
});
