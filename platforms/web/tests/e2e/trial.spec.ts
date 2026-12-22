// Trying looks in Jellyfesh Web (ADR-0046), against the mock code list (tests/mock/procodes.mjs):
// a look chosen in Settings › Appearance shows on the whole page at once with the bar "Trying a new
// look." (Undo and Keep); Undo, or leaving the section, brings the saved look back; Keep saves it
// for the next visit. Without Pro a glass style is tried all the same, the bar says keeping it needs
// Pro, and Keep opens the Pro sheet: a code entered there turns Pro on and the look is kept.
// Customize's settings are tried in its sheet, and closing the sheet undoes them. The build must
// read the mock list and know the test key, as .github/workflows/web.yml builds it for the tests.

import { expect, type Page, test } from '@playwright/test';
import { TEST_CODE } from '../mock/procodes.mjs';
import { nav, openApp } from './helpers';

const LIST = 'http://127.0.0.1:4650';

test.describe.configure({ mode: 'serial' });

let page: Page;

test.beforeAll(async ({ browser }) => {
  const response = await fetch(`${LIST}/__mock/pro-codes`, {
    method: 'POST',
    body: JSON.stringify({ codes: [TEST_CODE], check_at_launch: true, status: 200 }),
  });
  expect(response.status).toBe(204);
  page = await browser.newPage();
  await openApp(page);
});

test.afterAll(async () => {
  await page.close();
});

const bar = () => page.getByRole('region', { name: 'Trying a new look.' });
const appearance = () => page.evaluate(() => document.documentElement.dataset.appearance);
const saved = () => page.evaluate(() => (globalThis as any).jellyfesh.settings.savedValue.appearance as string);

async function openAppearance() {
  await nav(page, 'Settings').click();
  await page.getByRole('tab', { name: 'Appearance' }).click();
}

test('a theme is tried on the whole page; Undo and leaving bring the saved one back', async () => {
  await openAppearance();
  await expect(bar()).toBeHidden();
  const before = await appearance();
  const other = before === 'dark' ? 'Light' : 'Dark';
  await page.getByRole('radiogroup', { name: 'Theme' }).getByRole('radio', { name: other }).check();
  await expect(bar()).toBeVisible();
  await expect(bar()).toContainText('Keep it, or Undo to go back.');
  expect(await appearance()).toBe(other.toLowerCase());
  expect(await saved()).toBe('system');
  // Several changes make one trial.
  await page.getByRole('radiogroup', { name: 'Lyrics Size' }).getByRole('radio', { name: 'Large' }).check();
  expect(await page.evaluate(() => (globalThis as any).jellyfesh.trial.snapshot.changes)).toEqual(['Theme', 'LyricsSize']);
  await bar().getByRole('button', { name: 'Undo' }).click();
  await expect(bar()).toBeHidden();
  expect(await appearance()).toBe(before);
  await expect(page.getByRole('radiogroup', { name: 'Lyrics Size' }).getByRole('radio', { name: 'Medium' })).toBeChecked();

  // Leaving the section undoes what was not kept.
  await page.getByRole('radiogroup', { name: 'Theme' }).getByRole('radio', { name: other }).check();
  await expect(bar()).toBeVisible();
  await page.getByRole('tab', { name: 'Playback' }).click();
  expect(await appearance()).toBe(before);
  await page.getByRole('tab', { name: 'Appearance' }).click();
  await expect(bar()).toBeHidden();
  await expect(page.getByRole('radiogroup', { name: 'Theme' }).getByRole('radio', { name: 'System' })).toBeChecked();
});

test('Keep saves the look for the next visit; Reduce Motion and Transparency applies at once', async () => {
  await openAppearance();
  await page.getByRole('radiogroup', { name: 'Theme' }).getByRole('radio', { name: 'Dark' }).check();
  await page.getByRole('switch', { name: 'Reduce Motion and Transparency' }).check();
  expect(await page.evaluate(() => (globalThis as any).jellyfesh.settings.savedValue.reduce_effects)).toBe(true);
  await expect(bar()).toBeVisible();
  await bar().getByRole('button', { name: 'Keep' }).click();
  await expect(bar()).toBeHidden();
  expect(await saved()).toBe('dark');
  await page.goto('./?e2e');
  await expect(page.getByRole('heading', { name: 'Home', level: 1 })).toBeVisible();
  expect(await appearance()).toBe('dark');
  await page.evaluate(() =>
    (globalThis as any).jellyfesh.settings.update((d: any) => {
      d.appearance = 'system';
      d.reduce_effects = false;
    }),
  );
});

test('without Pro a glass style is tried; Keep opens the Pro sheet, and a code keeps it', async () => {
  await openAppearance();
  await page.getByRole('radiogroup', { name: 'Glass Style' }).getByRole('radio', { name: 'Smoked' }).check();
  await expect(bar()).toContainText('Keeping it needs Jellyfesh Pro.');
  await expect.poll(() => page.evaluate(() => (globalThis as any).jellyfesh.look.value.glass_style)).toBe('smoked');
  await bar().getByRole('button', { name: 'Keep' }).click();
  const pro = page.getByRole('dialog', { name: 'Jellyfesh Pro' });
  await expect(pro).toBeVisible();
  expect(await page.evaluate(() => (globalThis as any).jellyfesh.trial.snapshot.keeping)).toBe(true);
  expect(await page.evaluate(() => (globalThis as any).jellyfesh.settings.savedValue.glass_style)).toBe('standard');
  await pro.getByRole('button', { name: 'Enter Code…' }).click();
  const sheet = page.getByRole('dialog', { name: 'Enter Code' });
  await sheet.getByLabel('Code').fill(TEST_CODE);
  await sheet.getByRole('button', { name: 'Activate' }).click();
  await expect(sheet).toBeHidden();
  await expect(bar()).toBeHidden();
  expect(await page.evaluate(() => (globalThis as any).jellyfesh.settings.savedValue.glass_style)).toBe('smoked');
  expect(await page.evaluate(() => (globalThis as any).jellyfesh.look.value.glass_style)).toBe('smoked');
  // Back to Standard, kept (Pro is on: nothing to ask).
  await page.getByRole('radiogroup', { name: 'Glass Style' }).getByRole('radio', { name: 'Standard' }).check();
  await expect(bar()).toContainText('Keep it, or Undo to go back.');
  await bar().getByRole('button', { name: 'Keep' }).click();
  await expect(bar()).toBeHidden();
});

test('Customize’s settings are tried in its sheet; closing it undoes them', async () => {
  // The build's packages are unsigned here, so Customize is unofficial: Allow Unofficial Plugins
  // turns it on (its one warning accepted, as a sign-in does).
  await page.evaluate(() => (globalThis as any).jellyfesh.sources.host.setCommunitySwitch('accept'));
  await nav(page, 'Settings').click();
  await page.getByRole('tab', { name: 'Extensions' }).click();
  const card = page.locator('li', { has: page.getByRole('heading', { name: 'Customize' }) }).first();
  await card.getByRole('button', { name: 'Settings' }).click();
  const sheet = page.getByRole('dialog', { name: 'Customize' });
  await expect(sheet).toBeVisible();
  await expect(sheet.getByRole('button', { name: 'Save' })).toHaveCount(0);
  const corners = sheet.getByLabel('Corners');
  await corners.focus();
  await page.keyboard.press('End');
  await expect.poll(() => page.evaluate(() => (globalThis as any).jellyfesh.look.value.corner_scale)).toBe(2);
  await expect(sheet.getByRole('region', { name: 'Trying a new look.' })).toBeVisible();
  await sheet.getByRole('button', { name: 'Close' }).click();
  await expect(sheet).toBeHidden();
  await expect.poll(() => page.evaluate(() => (globalThis as any).jellyfesh.look.value.corner_scale)).toBe(1);
  expect(await page.evaluate(() => (globalThis as any).jellyfesh.trial.snapshot.active)).toBe(false);
});
