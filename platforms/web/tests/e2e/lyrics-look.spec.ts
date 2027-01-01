// The lyrics' menu, and words one by one (docs/ui.md; ADR-0059): "Aa" stands in Now Playing's top bar only while
// the lyrics show, and opens a menu beside them; the keyboard reaches every row and Esc closes it. Every change
// shows on the lyrics at once and is kept at once, without a bar that asks; a weight or a colour asks for
// Jellyfesh Pro there, and is a look to try in Settings. Words light from their start to their end, rise as they
// begin and, held, swell letter by letter, in any script; Calm only fills them, and with less movement asked for
// the whole line lights. The build must read the mock code list and know the test key, as
// .github/workflows/web.yml builds it for the tests.

import { expect, type Page, test } from '@playwright/test';
import { wav } from '../mock/media.mjs';
import { TEST_CODE } from '../mock/procodes.mjs';
import { dropSong, nav, openApp, settled, snapshot } from './helpers';

const SONG = wav(24, 330, { sampleRate: 8000 });
const stamp = (ms: number) => `00:${(ms / 1000).toFixed(2).padStart(5, '0')}`;

/** Each word and how long it is, ms: of every line the last one is held. */
const LINES: [start: number, words: [text: string, ms: number][]][] = [
  [1_000, [['Every ', 400], ['lantern ', 600], ['stays', 1500]]],
  [4_000, [['夜の', 600], ['歌', 1400]]],
  [7_000, [['별이 ', 600], ['온다', 1400]]],
  [10_000, [['夜里', 600], ['海', 1400]]],
];
const LRC = LINES.map(([start, words]) => {
  let at = start;
  const text = words.map(([word, ms]) => {
    const piece = `<${stamp(at)}>${word}`;
    at += ms;
    return piece;
  });
  return `[${stamp(start)}]${text.join('')}<${stamp(at)}>`;
}).join('\n');
/** The same lines, with times for their starts only. */
const PLAIN = LINES.map(([start, words]) => `[${stamp(start)}]${words.map(([word]) => word).join('')}`).join('\n');

const app = <T>(page: Page, read: string): Promise<T> => page.evaluate(`(() => { const app = globalThis.jellyfesh; return ${read}; })()`);
const saved = (page: Page) => app<Record<string, unknown>>(page, 'JSON.parse(JSON.stringify(app.settings.savedValue))');
const pane = (page: Page) => page.getByRole('region', { name: 'Lyrics' }).locator('.lyrics');
const aa = (page: Page) => page.getByRole('button', { name: 'Lyrics Look' });
const menu = (page: Page) => page.getByRole('dialog', { name: 'Lyrics Look' });
const trying = (page: Page) => page.getByRole('region', { name: 'Trying a new look.' });
const seek = (page: Page, ms: number) => page.evaluate((ms) => (globalThis as any).jellyfesh.player.seek(ms), ms);
const change = (page: Page, part: object) =>
  page.evaluate((part) => (globalThis as any).jellyfesh.settings.update((d: any) => Object.assign(d, part)), part);

/** Now Playing with the lyrics, the song paused at its start. */
async function open(page: Page, lyrics = LRC) {
  await openApp(page);
  await dropSong(page, 'Salt Lamp', SONG, { extension: 'lrc', text: lyrics });
  await page.evaluate(() => (globalThis as any).jellyfesh.player.pause());
  await expect.poll(async () => (await snapshot(page)).playing).toBe(false);
  await seek(page, 0);
  await page.getByRole('button', { name: 'Open Now Playing' }).click();
  await expect(pane(page)).toBeVisible();
  await settled(page);
}

async function openMenu(page: Page) {
  await aa(page).click();
  await expect(menu(page)).toBeVisible();
  await settled(page);
}

const style = (page: Page, selector: string, property: string) =>
  pane(page)
    .locator(selector)
    .first()
    .evaluate((element, property) => getComputedStyle(element).getPropertyValue(property), property);

test('it is there while the lyrics are, and opens and closes as menus do', async ({ page }) => {
  await open(page);
  const views = page.getByRole('toolbar', { name: 'Now Playing views' });
  await expect(aa(page)).toBeVisible();
  await views.getByRole('button', { name: 'Info' }).click();
  await expect(aa(page)).toHaveCount(0);
  await views.getByRole('button', { name: 'Lyrics' }).click();
  await expect(aa(page)).toBeVisible();

  // With the keyboard: it opens on its first row, and Tab goes through all of them in their order.
  await aa(page).focus();
  await page.keyboard.press('Enter');
  await expect(menu(page)).toBeVisible();
  await expect(aa(page)).toHaveAttribute('aria-expanded', 'true');
  await expect(menu(page).getByRole('slider', { name: 'Lyrics Size' })).toBeFocused();
  const reached: unknown[] = [];
  for (let at = 0; at < 14; at += 1) {
    reached.push(
      await page.evaluate(() => {
        const control = document.activeElement as HTMLInputElement;
        const label = control.labels?.[0];
        return control.getAttribute('aria-label') ?? (label?.querySelector('.label') ?? label)?.firstChild?.textContent?.trim() ?? control.textContent?.trim();
      }),
    );
    await page.keyboard.press('Tab');
  }
  expect(reached).toEqual([
    'Lyrics Size',
    'Font',
    'Weight',
    'Artwork',
    'Custom Colour…',
    'Word by Word',
    'Words Rise',
    'Long Notes Grow',
    'Estimate the Words',
    'Start',
    'Show Translations',
    'Show Romanization',
    'Gradual Change',
    expect.any(String),
  ]);

  // Esc closes it, and only it; the focus goes back to its button.
  await menu(page).getByRole('switch', { name: 'Gradual Change' }).focus();
  await page.keyboard.press('Escape');
  await expect(menu(page)).toBeHidden();
  await expect(page.getByRole('dialog', { name: 'Now Playing' })).toBeVisible();
  await expect(aa(page)).toBeFocused();
  await expect(aa(page)).toHaveAttribute('aria-expanded', 'false');
  // So do the button again, its own Close and a click elsewhere.
  for (const closes of [aa(page), menu(page).getByRole('button', { name: 'Close' })]) {
    await openMenu(page);
    await closes.click();
    await expect(menu(page)).toBeHidden();
  }
  await openMenu(page);
  await page.mouse.click(1270, 400);
  await expect(menu(page)).toBeHidden();
});

test('it leaves the lyrics in sight, and lies at the lower edge of a phone', async ({ page }) => {
  await open(page);
  for (const [width, height] of [
    [1280, 800],
    [1000, 700],
    [800, 700],
    [390, 780],
  ]) {
    await page.setViewportSize({ width, height });
    if (width < 761) await page.getByRole('toolbar', { name: 'Now Playing views' }).getByRole('button', { name: 'Lyrics' }).click();
    await expect(pane(page)).toBeVisible();
    await settled(page);
    await seek(page, 3_000);
    await openMenu(page);
    const [box, line] = [(await menu(page).boundingBox())!, (await pane(page).locator('.line.active').boundingBox())!];
    const size = `${width} px`;
    if (width < 761) {
      expect(box.width, size).toBe(width);
      expect(box.y + box.height, size).toBeGreaterThanOrEqual(height);
      // The line being sung stands over it.
      expect(line.y + line.height, size).toBeLessThanOrEqual(box.y);
    } else {
      expect(box.width, size).toBe(320);
      expect(box.x, size).toBeGreaterThanOrEqual(0);
      expect(box.y + box.height, size).toBeLessThanOrEqual(height);
      // It covers a fifth of the line at most.
      expect(Math.max(0, Math.min(box.x + box.width, line.x + line.width) - Math.max(box.x, line.x)) / line.width, size).toBeLessThan(0.2);
    }
    await page.keyboard.press('Escape');
    await expect(menu(page)).toBeHidden();
  }
});

test('every change shows on the lyrics at once and is kept; Reset to Defaults takes them back', async ({ page }) => {
  await open(page);
  await seek(page, 3_000);
  await openMenu(page);
  const first = { size: await style(page, '.text', 'font-size'), font: await style(page, '.ink', 'font-family') };
  await expect(menu(page).getByRole('button', { name: 'Reset to Defaults' })).toHaveCount(0);

  const size = menu(page).getByRole('slider', { name: 'Lyrics Size' });
  await size.focus();
  for (let press = 0; press < 4; press += 1) await page.keyboard.press('ArrowRight');
  await expect(menu(page).getByText('120 %')).toBeVisible();
  expect(Number.parseFloat(await style(page, '.text', 'font-size'))).toBeCloseTo(Number.parseFloat(first.size) * 1.2, 1);
  await page.keyboard.press('End');
  await expect(size).toHaveValue('200');
  await page.keyboard.press('Home');
  await expect(size).toHaveValue('60');

  await menu(page).getByRole('button', { name: /^Font/ }).click();
  await menu(page).locator('label', { hasText: 'Serif' }).click();
  await expect(menu(page).getByRole('button', { name: /^Font/ })).toContainText('Serif');
  await expect.poll(() => style(page, '.ink', 'font-family')).not.toBe(first.font);
  // The rest of the app keeps its own.
  expect(await page.evaluate(() => getComputedStyle(document.body).fontFamily)).toBe(first.font);

  await menu(page).getByRole('switch', { name: 'Word by Word' }).uncheck();
  for (const inner of ['Words Rise', 'Long Notes Grow', 'Estimate the Words']) {
    await expect(menu(page).getByRole('switch', { name: inner })).toHaveCount(0);
  }
  await menu(page).getByRole('switch', { name: 'Word by Word' }).check();
  await menu(page).getByRole('switch', { name: 'Words Rise' }).uncheck();
  await menu(page).getByText('Centre', { exact: true }).click();
  await expect(pane(page)).toHaveClass(/center/);
  await menu(page).getByRole('switch', { name: 'Gradual Change' }).uncheck();

  // Kept as they were made, and nothing asks about them.
  const made = { lyrics_scale: 0.6, lyrics_font: 'serif', word_rise: false, lyrics_align: 'center', lyrics_gradual: false };
  expect(await saved(page)).toMatchObject(made);
  await expect(trying(page)).toHaveCount(0);
  await page.goto('./?e2e');
  await expect(page.getByRole('heading', { name: 'Home', level: 1 })).toBeVisible();
  expect(await saved(page)).toMatchObject(made);

  // In Settings they stand in their own rows, with the ones that are the lyrics' alone.
  await nav(page, 'Settings').click();
  await page.getByRole('tab', { name: 'Appearance' }).click();
  const rows = page.getByRole('region', { name: 'Lyrics', exact: true });
  await expect(rows.getByRole('slider', { name: 'Lyrics Size' })).toHaveValue('60');
  await expect(rows.getByRole('button', { name: /^Font/ })).toContainText('Serif');
  await expect(rows.getByRole('switch', { name: 'Words Rise' })).not.toBeChecked();

  await open(page);
  await openMenu(page);
  await menu(page).getByRole('button', { name: 'Reset to Defaults' }).click();
  await expect(menu(page).getByRole('button', { name: 'Reset to Defaults' })).toHaveCount(0);
  await expect(size).toHaveValue('100');
  expect(await saved(page)).toMatchObject({ lyrics_scale: 1, lyrics_font: null, word_rise: true, lyrics_align: 'start', lyrics_gradual: true });
  expect(await style(page, '.text', 'font-size')).toBe(first.size);
  // A double click on the size gives 100 %, too.
  await size.fill('140');
  await menu(page).getByText('Lyrics Size').dblclick();
  await expect(size).toHaveValue('100');
});

test('a weight or a colour asks for Jellyfesh Pro in the menu, and is tried in Settings', async ({ page }) => {
  const listed = await fetch('http://127.0.0.1:4650/__mock/pro-codes', {
    method: 'POST',
    body: JSON.stringify({ codes: [TEST_CODE], check_at_launch: true, status: 200 }),
  });
  expect(listed.status).toBe(204);
  await open(page);
  await seek(page, 3_000);
  const pro = page.getByRole('dialog', { name: 'Jellyfesh Pro' });
  const before = { weight: await style(page, '.text', 'font-weight'), lit: await style(page, '.active .text', '--lyrics-lit') };
  const choices: [string, (page: Page) => Promise<unknown>][] = [
    ['a weight', (page) => menu(page).getByLabel('Weight').selectOption({ label: 'Heavy' })],
    // A click, as a choice that is not made does not stay checked.
    ['a colour', (page) => menu(page).getByRole('radio', { name: 'Coral' }).click({ force: true })],
    ['another colour', (page) => menu(page).getByLabel('Custom Colour…').click({ force: true })],
  ];
  for (const [name, choose] of choices) {
    await openMenu(page);
    await expect(menu(page).getByLabel('Jellyfesh Pro', { exact: true })).toHaveCount(2);
    await choose(page);
    await expect(pro, name).toBeVisible();
    await pro.getByRole('button', { name: 'Close' }).click();
    await expect(pro).toBeHidden();
    if (await menu(page).isVisible()) await page.keyboard.press('Escape');
    await expect(menu(page)).toBeHidden();
  }
  expect(await saved(page)).toMatchObject({ lyrics_weight: null, lyrics_colour: null });
  expect({ weight: await style(page, '.text', 'font-weight'), lit: await style(page, '.active .text', '--lyrics-lit') }).toEqual(before);

  // In Settings they are looks to try; Keep asks for Pro.
  await page.keyboard.press('Escape');
  await nav(page, 'Settings').click();
  await page.getByRole('tab', { name: 'Appearance' }).click();
  const rows = page.getByRole('region', { name: 'Lyrics', exact: true });
  await rows.getByLabel('Weight').selectOption({ label: 'Heavy' });
  await rows.getByRole('radio', { name: 'Coral' }).check({ force: true });
  await expect(trying(page)).toContainText('Keeping it needs Jellyfesh Pro.');
  await expect.poll(() => app(page, 'app.look.value.lyrics_weight')).toBe('Heavy');
  await trying(page).getByRole('button', { name: 'Keep' }).click();
  await pro.getByRole('button', { name: 'Enter Code…' }).click();
  const code = page.getByRole('dialog', { name: 'Enter Code' });
  await code.getByLabel('Code').fill(TEST_CODE);
  await code.getByRole('button', { name: 'Activate' }).click();
  await expect(trying(page)).toBeHidden();
  expect(await saved(page)).toMatchObject({ lyrics_weight: 'heavy', lyrics_colour: { kind: 'custom', rgb: 0xff5a5f } });

  // With Pro the menu changes them at once.
  await page.getByRole('button', { name: 'Open Now Playing' }).click();
  await expect(pane(page)).toBeVisible();
  await settled(page);
  await openMenu(page);
  await expect(menu(page).getByLabel('Jellyfesh Pro', { exact: true })).toHaveCount(0);
  await expect(menu(page).getByRole('radio', { name: 'Coral' })).toBeChecked();
  await menu(page).getByRole('radio', { name: 'Sky Blue' }).check({ force: true });
  await menu(page).getByLabel('Weight').selectOption({ label: 'Medium' });
  await expect.poll(() => style(page, '.text', 'font-weight')).toBe('500');
  expect(await saved(page)).toMatchObject({ lyrics_weight: 'medium', lyrics_colour: { kind: 'custom', rgb: 0x64d2ff } });
  await expect(pro).toBeHidden();
});

test('lyrics with times for lines only say so, and light word by word once their words are estimated', async ({ page }) => {
  await open(page, PLAIN);
  await seek(page, 2_000);
  await expect(pane(page).locator('.word')).toHaveCount(0);
  await openMenu(page);
  const note = menu(page).getByText('This song’s lyrics have times for lines only.');
  await expect(note).toBeVisible();
  await menu(page).getByRole('switch', { name: 'Estimate the Words' }).check();
  await expect(note).toHaveCount(0);
  await expect(pane(page).locator('.line.active .word').first()).toBeVisible();
  await page.keyboard.press('Escape');
  // Info goes on saying what the lyrics have.
  await page.getByRole('toolbar', { name: 'Now Playing views' }).getByRole('button', { name: 'Info' }).click();
  await expect(page.getByRole('region', { name: 'Info' }).getByText('Line by line', { exact: true })).toBeVisible();
});

/** How the line being sung is drawn now: how far up each of its boxes is (of the text's size), how large each letter
 *  of a held word, and how each word lights. */
const drawn = (page: Page) =>
  pane(page).evaluate((pane) => {
    const line = pane.querySelector<HTMLElement>('.line.active')!;
    const size = Number.parseFloat(getComputedStyle(line.querySelector('.text')!).fontSize);
    const numbers = (value: string) => (value === 'none' ? [0, 0] : value.split(' ').map(Number.parseFloat));
    return {
      up: [...line.querySelectorAll('.atom')].map((atom) => Number((-(numbers(getComputedStyle(atom).translate)[1] ?? 0) / size).toFixed(3))),
      letters: [...line.querySelectorAll('.letter')].map((letter) => Number((Number.parseFloat(getComputedStyle(letter).scale) || 1).toFixed(3))),
      words: [...line.querySelectorAll('.word')].map((word) => (word.classList.contains('sung') ? 'sung' : word.classList.contains('current') ? 'current' : 'to come')),
    };
  });

/** As `drawn`, `ms` of the song, when everything that moves for it has come to rest. */
async function at(page: Page, ms: number) {
  await seek(page, ms);
  await expect
    .poll(() => pane(page).evaluate((pane) => pane.getAnimations({ subtree: true }).filter((a) => a.playState === 'running').length))
    .toBe(0);
  return drawn(page);
}

test('a word rises as it begins, and the letters of a long note swell one after another, in every script', async ({ page }) => {
  await open(page);
  // Before the long note: the word being sung is up by 6 % of the text's size, and the one before it.
  expect(await at(page, 1_700)).toEqual({ up: [0.06, 0.06, 0], letters: [1, 1, 1, 1, 1], words: ['sung', 'current', 'to come'] });
  // In it: its letters one after another, from the first to the last, never beyond 108 %.
  const largest: number[] = [];
  for (const ms of [2_350, 2_750, 3_150]) {
    const { up, letters, words } = await at(page, ms);
    expect(up).toEqual([0.06, 0.06, 0.06]);
    expect(words).toEqual(['sung', 'sung', 'current']);
    expect(Math.max(...letters)).toBeGreaterThan(1.05);
    expect(Math.max(...letters)).toBeLessThanOrEqual(1.08);
    expect(Math.min(...letters)).toBeLessThan(1.02);
    largest.push(letters.indexOf(Math.max(...letters)));
  }
  expect(largest).toEqual([...largest].sort());
  expect(new Set(largest).size).toBe(3);
  // The other scripts' held words, half way through their first letter.
  for (const [ms, letters] of [
    [5_300, 1],
    [7_950, 2],
    [11_300, 1],
  ]) {
    const now = await at(page, ms);
    expect(now.letters, `${ms} ms`).toHaveLength(letters);
    expect(Math.max(...now.letters), `${ms} ms`).toBeGreaterThan(1.02);
    expect(now.up, `${ms} ms`).toEqual([0.06, 0.06]);
  }
});

test('as much moves as was asked for', async ({ page }) => {
  await open(page);
  const whole = { up: [0, 0, 0], letters: [], words: ['sung', 'sung', 'sung'] };
  const filled = { up: [0, 0, 0], letters: [], words: ['sung', 'sung', 'current'] };
  // Its own switches.
  await change(page, { word_rise: false });
  expect((await at(page, 2_750)).up).toEqual([0, 0, 0]);
  await change(page, { word_rise: true, word_grow: false });
  expect(await at(page, 2_750)).toEqual({ ...filled, up: [0.06, 0.06, 0.06] });
  await change(page, { word_grow: true, word_by_word: false });
  expect(await at(page, 2_750)).toEqual(whole);
  // How much moves in the whole app.
  await change(page, { word_by_word: true, animations: 'calm' });
  expect(await at(page, 2_750)).toEqual(filled);
  await change(page, { animations: 'off' });
  expect(await at(page, 2_750)).toEqual(whole);
  expect((await at(page, 1_700)).words).toEqual(['sung', 'sung', 'to come']);
  await change(page, { animations: 'lively', reduce_effects: true });
  expect(await at(page, 1_700)).toEqual(whole);
});
