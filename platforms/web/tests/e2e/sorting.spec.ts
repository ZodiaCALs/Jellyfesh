// AI Sorting in Jellyfesh Web (ADR-0030 §10; docs/ui.md, "AI Sorting"), against the mock Subsonic
// server's invented library: Sort… on a Jellyfesh playlist and on a source playlist, the Pro sheet
// while Pro is off, Group By Language and Singer, Mood unavailable with the plugin's reason (the
// browser has no text model), Make a Playlist for Each Group, Sort Playlist, and Clear Sorting
// Results in Settings › Extensions › AI Sorting. With JF_SHOTS=<folder>, it saves screenshots of the
// sheet and the card there.
//
// Pro comes from the test code entered here, listed by the mock code list (tests/mock/procodes.mjs),
// which is signed with the test seed ([7; 32], key id 3). The list is accepted only by a build made
// with that key's public key and the mock's address: JF_LICENCE_PUBLIC_KEYS=3:ea4a6c63e29c520abef55
// 07b132ec5f9954776aebebe7b92421eea691446d22c and JF_PRO_CODES_URL=http://127.0.0.1:4650/pro-codes/
// pro-codes.json when the WebAssembly is built (.github/workflows/web.yml does so; docs/web.md).

import { expect, type Locator, type Page, test } from '@playwright/test';
import { TEST_CODE } from '../mock/procodes.mjs';
import { nav, openAlbum, openApp, settled, signInSubsonic, sourceCard } from './helpers';

/** The mock's playlist has Lanterns, Night Ferry and Still Water; 海の灯 is added to the copy. */
const MIX = 'Walk Mix';
const SHOTS = process.env.JF_SHOTS;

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

async function openExtensions() {
  await nav(page, 'Settings').click();
  await page.getByRole('tab', { name: 'Extensions' }).click();
  return sourceCard(page, 'AI Sorting');
}

async function openPlaylist(name: string) {
  await nav(page, 'Playlists').click();
  await page.getByRole('button', { name: `Open ${name}`, exact: true }).click();
  await expect(page.getByRole('heading', { name, level: 1 })).toBeVisible();
}

async function openSourcePlaylist() {
  await nav(page, 'Playlists').click();
  await page.getByRole('region', { name: 'Subsonic' }).getByRole('button', { name: 'Open Evening Walk' }).click();
  await expect(page.getByRole('heading', { name: 'Evening Walk', level: 1 })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Play Night Ferry' })).toBeVisible();
}

/** A group's row: its name and number of songs. */
function row(name: string, songs: string) {
  return new RegExp(`^\\s*${name}\\s*${songs}\\s*$`);
}

/**
 * The sheet's footer buttons in the order they are shown (by rows, top to bottom, then left to
 * right), after checking that Tab goes from one to the next in that order.
 */
async function tabOrder(sheet: Locator): Promise<string[]> {
  const footer = sheet.locator('.footer');
  await settled(sheet.page());
  const shown: { name: string; x: number; y: number }[] = [];
  for (const button of await footer.getByRole('button').all()) {
    const box = (await button.boundingBox())!;
    shown.push({ name: (await button.textContent())!.trim(), x: box.x, y: box.y });
  }
  shown.sort((a, b) => (Math.abs(a.y - b.y) > 4 ? a.y - b.y : a.x - b.x));
  await footer.getByRole('button', { name: shown[0].name, exact: true }).focus();
  for (const next of shown.slice(1)) {
    await page.keyboard.press('Tab');
    await expect(footer.getByRole('button', { name: next.name, exact: true })).toBeFocused();
  }
  return shown.map((s) => s.name);
}

/** Sort… in a playlist's More menu: its sheet. */
async function openSort(name: string) {
  await page.getByRole('button', { name: `More for ${name}` }).click();
  await page.getByRole('menuitem', { name: 'Sort…' }).click();
  const sheet = page.getByRole('dialog', { name: `Sort “${name}”` });
  await expect(sheet).toBeVisible();
  return sheet;
}

test('Settings › Extensions › AI Sorting: no text model in the browser; Sort… needs AI Sorting on', async () => {
  const card = await openExtensions();
  await expect(card.getByText(/^Version \d+\.\d+\.\d+ · Jellyfesh$/)).toBeVisible();
  // No sign-in.
  await expect(card.getByText('Not signed in')).toHaveCount(0);
  await expect(card.getByRole('button', { name: 'Sign In', exact: true })).toHaveCount(0);
  // On from the start: official builds start AI Sorting on; unsigned ones make it unofficial, on
  // since signing in (beforeAll) turned on Allow Unofficial Plugins, and every unofficial plugin
  // with it. Off, Sort… is not offered.
  const enabled = card.getByRole('switch', { name: 'Enabled' });
  await expect(enabled).toBeChecked();
  await enabled.click();
  await expect(enabled).not.toBeChecked();
  await openSourcePlaylist();
  await page.getByRole('button', { name: 'More for Evening Walk' }).click();
  await expect(page.getByRole('menuitem', { name: 'Save as Playlist…' })).toBeVisible();
  await expect(page.getByRole('menuitem', { name: 'Sort…' })).toHaveCount(0);
  await page.keyboard.press('Escape');
  // On again, with no question.
  await openExtensions();
  await enabled.click();
  await expect(enabled).toBeChecked();
  // On, as in the apps: where they list the text model, a line saying the browser has none; and
  // Clear Sorting Results.
  await expect(
    card.getByText('The text model isn’t available in Jellyfesh Web: grouping by mood and guessing missing styles need the Jellyfesh app.'),
  ).toBeVisible();
  await expect(card.getByRole('button', { name: 'Clear Sorting Results' })).toBeVisible();
  if (SHOTS) await card.screenshot({ path: `${SHOTS}/ai-sorting-card.png`, animations: 'disabled' });
  // Its settings: the plugin's own schema.
  await card.getByRole('button', { name: 'Settings' }).click();
  const settings = page.getByRole('dialog', { name: 'AI Sorting' });
  await expect(settings.getByText('Group Cantonese songs apart from Mandarin', { exact: false })).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(settings).toBeHidden();
});

test('Sort… opens the Pro sheet while Pro is off', async () => {
  // A Jellyfesh playlist from the server's: Lanterns, Night Ferry, Still Water; then 海の灯.
  await openSourcePlaylist();
  await page.getByRole('button', { name: 'More for Evening Walk' }).click();
  await page.getByRole('menuitem', { name: 'Save as Playlist…' }).click();
  const naming = page.getByRole('dialog', { name: 'Save as Playlist' });
  await naming.getByLabel('Name').fill(MIX);
  await naming.getByRole('button', { name: 'Save' }).click();
  await expect(page.getByText(`Saved as “${MIX}”`)).toBeVisible();
  await openAlbum(page, 'Subsonic', 'Paper Lanterns');
  await page.getByRole('button', { name: 'More for 海の灯' }).click();
  await page.getByRole('menuitem', { name: 'Add to Playlist…' }).click();
  await page.getByRole('dialog', { name: 'Add to Playlist' }).getByRole('button', { name: new RegExp(`^${MIX}`) }).click();

  for (const [open, name] of [
    [() => openPlaylist(MIX), MIX],
    [openSourcePlaylist, 'Evening Walk'],
  ] as const) {
    await open();
    await page.getByRole('button', { name: `More for ${name}` }).click();
    await page.getByRole('menuitem', { name: 'Sort…' }).click();
    const sheet = page.getByRole('dialog', { name: 'Jellyfesh Pro' });
    await expect(sheet.getByText('AI Sorting groups a playlist by language, singer, style and mood.', { exact: false })).toBeVisible();
    await sheet.getByRole('button', { name: 'Not Now' }).click();
    await expect(sheet).toBeHidden();
  }
  expect(await page.evaluate(() => (globalThis as any).jellyfesh.aiSorting.remembered)).toBe(0);
});

test('a code turns Pro on', async () => {
  await openExtensions();
  await page.getByRole('button', { name: 'Enter Code…' }).click();
  const sheet = page.getByRole('dialog', { name: 'Enter Code' });
  await sheet.getByLabel('Code').fill(TEST_CODE.toLowerCase());
  await sheet.getByRole('button', { name: 'Activate' }).click();
  await expect(sheet).toBeHidden();
  await expect(page.getByText('Pro is on · code …-JFWEB · checked today')).toBeVisible();
});

test('groups a Jellyfesh playlist by Language and by Singer; Mood is unavailable', async () => {
  await openPlaylist(MIX);
  const sheet = await openSort(MIX);
  const by = sheet.getByRole('radiogroup', { name: 'Group By' });
  await expect(by.getByRole('radio')).toHaveCount(4);
  await expect(by.getByRole('radio', { checked: true })).toHaveCount(0);
  const groups = sheet.getByRole('list', { name: 'Groups' });

  // Language: 海の灯 by its title and lyrics; the other titles say too little, and no lyrics.
  await by.getByRole('radio', { name: 'Language' }).check();
  await expect(groups.getByRole('listitem')).toHaveText([row('Japanese', '1 song'), row('Unknown Language', '3 songs')], { timeout: 30_000 });
  if (SHOTS) await page.screenshot({ path: `${SHOTS}/sort-sheet-language.png`, animations: 'disabled' });
  await expect(sheet.getByRole('button', { name: 'Sort Playlist' })).toBeVisible();
  await expect(sheet.getByRole('button', { name: 'Make a Playlist for Each Group' })).toBeVisible();

  // Singer: the core decides it from the artists, without the plugin.
  await by.getByRole('radio', { name: 'Singer' }).check();
  await expect(groups.getByRole('listitem')).toHaveText([row('Glass Harbour', '2 songs'), row('Tidal Choir', '2 songs')]);

  // Mood needs a text model: the plugin's reason, no groups, nothing to make.
  await by.getByRole('radio', { name: 'Mood' }).check();
  await expect(sheet.getByText('there is no text model on this device')).toBeVisible();
  if (SHOTS) await sheet.screenshot({ path: `${SHOTS}/sort-sheet-mood.png`, animations: 'disabled' });
  await expect(groups).toHaveCount(0);
  await expect(sheet.getByRole('button', { name: 'Make a Playlist for Each Group' })).toHaveCount(0);
  await expect(sheet.getByRole('button', { name: 'Sort Playlist' })).toHaveCount(0);

  // Closing keeps what was sorted: the language verdicts are remembered.
  await sheet.getByRole('button', { name: 'Done' }).click();
  await expect(sheet).toBeHidden();
  expect(await page.evaluate(() => (globalThis as any).jellyfesh.aiSorting.remembered)).toBeGreaterThan(0);
});

test('Tab reaches the footer’s buttons in the order they are shown', async () => {
  await openSort(MIX);
  // Found by its role here, as its title changes with the language below.
  const sheet = page.locator('dialog[open]');
  await expect(sheet.getByRole('list').getByRole('listitem')).toHaveCount(2);
  // Wider than a phone: Done, then the grouping's actions, on one row; or, where the fonts make the
  // actions too wide to sit beside Done (as on CI's runner), the actions on a row of their own above
  // it. Either way Tab follows what is shown, which tabOrder checks.
  expect([
    ['Done', 'Make a Playlist for Each Group', 'Sort Playlist'],
    ['Make a Playlist for Each Group', 'Sort Playlist', 'Done'],
  ]).toContainEqual(await tabOrder(sheet));
  // In Japanese the actions are longer and may take a row of their own above Done: Tab follows.
  await page.evaluate(() => (globalThis as any).jellyfesh.settings.update((d: any) => (d.language = 'ja')));
  await expect(sheet.getByRole('button', { name: '完了' })).toBeVisible();
  await page.waitForTimeout(300);
  expect(await tabOrder(sheet)).toHaveLength(3);
  await page.evaluate(() => (globalThis as any).jellyfesh.settings.update((d: any) => (d.language = null)));
  // A phone: one under another, Sort Playlist first and Done last.
  await page.setViewportSize({ width: 390, height: 844 });
  await page.waitForTimeout(300);
  expect(await tabOrder(sheet)).toEqual(['Sort Playlist', 'Make a Playlist for Each Group', 'Done']);
  await page.setViewportSize({ width: 1280, height: 800 });
  await sheet.getByRole('button', { name: 'Done' }).click();
  await expect(sheet).toBeHidden();
});

test('Make a Playlist for Each Group makes “{name} – {group}” and leaves the playlist', async () => {
  const sheet = await openSort(MIX);
  await sheet.getByRole('radio', { name: 'Singer' }).check();
  await expect(sheet.getByRole('list', { name: 'Groups' }).getByRole('listitem')).toHaveCount(2);
  await sheet.getByRole('button', { name: 'Make a Playlist for Each Group' }).click();
  await expect(sheet).toBeHidden();

  await openPlaylist(`${MIX} – Glass Harbour`);
  await expect(page.getByRole('list', { name: `${MIX} – Glass Harbour` }).getByRole('button', { name: /^Play / })).toHaveText([
    /Lanterns/,
    /Still Water/,
  ]);
  await openPlaylist(`${MIX} – Tidal Choir`);
  await expect(page.getByRole('list', { name: `${MIX} – Tidal Choir` }).getByRole('button', { name: /^Play / })).toHaveText([
    /Night Ferry/,
    /海の灯/,
  ]);
  await openPlaylist(MIX);
  await expect(page.getByRole('list', { name: MIX }).getByRole('button', { name: /^Play / })).toHaveText([
    /Lanterns/,
    /Night Ferry/,
    /Still Water/,
    /海の灯/,
  ]);
});

test('Sort Playlist puts the songs in group order', async () => {
  await openPlaylist(MIX);
  const sheet = await openSort(MIX);
  // The grouping last chosen shows again.
  await expect(sheet.getByRole('radio', { name: 'Singer' })).toBeChecked();
  await expect(sheet.getByRole('list', { name: 'Groups' }).getByRole('listitem')).toHaveCount(2);
  await sheet.getByRole('button', { name: 'Sort Playlist' }).click();
  await expect(sheet).toBeHidden();
  await expect(page.getByRole('list', { name: MIX }).getByRole('button', { name: /^Play / })).toHaveText([
    /Lanterns/,
    /Still Water/,
    /Night Ferry/,
    /海の灯/,
  ]);
});

test('a source playlist offers the grouping and Make a Playlist for Each Group, not Sort Playlist', async () => {
  await openSourcePlaylist();
  const sheet = await openSort('Evening Walk');
  await sheet.getByRole('radio', { name: 'Singer' }).check();
  await expect(sheet.getByRole('list', { name: 'Groups' }).getByRole('listitem')).toHaveText(
    [row('Glass Harbour', '2 songs'), row('Tidal Choir', '1 song')],
    { timeout: 30_000 },
  );
  await expect(sheet.getByRole('button', { name: 'Make a Playlist for Each Group' })).toBeVisible();
  await expect(sheet.getByRole('button', { name: 'Sort Playlist' })).toHaveCount(0);
  await sheet.getByRole('button', { name: 'Done' }).click();
  await expect(sheet).toBeHidden();
});

test('Clear Sorting Results forgets the remembered verdicts', async () => {
  expect(await page.evaluate(() => (globalThis as any).jellyfesh.aiSorting.remembered)).toBeGreaterThan(0);
  const card = await openExtensions();
  await card.getByRole('button', { name: 'Clear Sorting Results' }).click();
  await expect(page.getByText('Sorting Results Cleared')).toBeVisible();
  expect(await page.evaluate(() => (globalThis as any).jellyfesh.aiSorting.remembered)).toBe(0);
});
