// Gradual Change (ADR-0051; docs/ui.md): with the switch on, as it is unless someone turned it off, a line
// takes 600 ms to become the current one and to stop being it, without a jump in any of its words'
// colours; the sung part of a word ends in a soft edge that starts before the word and ends after it; and
// the lines fade over 24 % of the pane at its top and bottom. Off: dur-2, a sharp edge, 12 %. With Reduce
// Motion the whole line lights at once. It is a look, tried with Keep and Undo, and the lyrics bar, the
// mini player and Desktop Lyrics follow it for the edge.
//
// With JF_SHOTS=<folder>, it keeps pictures of the pane there, on and off.

import { join } from 'node:path';
import { expect, type Page, test } from '@playwright/test';
import { wav } from '../mock/media.mjs';
import { dropSong, nav, openApp, snapshot } from './helpers';

const SHOTS = process.env.JF_SHOTS;
const SONG = wav(30, 330, { sampleRate: 8000 });
const LINES = [
  'Morning folds the harbour into light',
  'Every rope and mast remembers night',
  'Slow tide carry me over the bay',
  'Lanterns lean against the falling rain',
  'Paper boats are waiting for the wind',
  'Nobody counts the hours of the sea',
  'Good morning ferry good morning town',
];
const stamp = (ms: number) => `00:${String(Math.floor(ms / 1000)).padStart(2, '0')}.${String(Math.floor((ms % 1000) / 10)).padStart(2, '0')}`;
/** Each line 4 s long, its words as long as each other. */
const LRC = LINES.map((line, index) => {
  const [from, words] = [1000 + index * 4000, line.split(' ')];
  const step = 4000 / words.length;
  return `[${stamp(from)}]${words.map((word, w) => `<${stamp(from + w * step)}>${word}`).join(' ')}<${stamp(from + 4000)}>`;
}).join('\n');
/** The same, timed line by line. */
const PLAIN = LINES.map((line, index) => `[${stamp(1000 + index * 4000)}]${line}`).join('\n');

const pane = (page: Page) => page.getByRole('region', { name: 'Lyrics' }).locator('.lyrics');
const seek = (page: Page, ms: number) => page.evaluate((ms) => (globalThis as any).jellyfesh.player.seek(ms), ms);
const change = (page: Page, part: object) =>
  page.evaluate((part) => (globalThis as any).jellyfesh.settings.update((d: any) => Object.assign(d, part)), part);

async function open(page: Page, lyrics = LRC, name = 'Harbour Morning') {
  await openApp(page);
  await dropSong(page, name, SONG, { extension: 'lrc', text: lyrics });
  await page.evaluate(() => (globalThis as any).jellyfesh.player.pause());
  await expect.poll(async () => (await snapshot(page)).playing).toBe(false);
  await page.getByRole('button', { name: 'Open Now Playing' }).click();
  await expect(pane(page)).toBeVisible();
  await page.waitForTimeout(500);
}

/** Seeks, stops every change of colour that starts, and says how the two lines look `at` each of these
 *  moments of it: a line's ink, and its lit and unsung words' colours as they are drawn. */
function changing(page: Page, ms: number, lines: number[], at: number[]) {
  return pane(page).evaluate(
    async (pane, { ms, lines, at }) => {
      (globalThis as any).jellyfesh.player.seek(ms);
      await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
      const changes = pane.getAnimations({ subtree: true }).filter((a) => {
        const property = (a as CSSTransition).transitionProperty;
        return property === 'opacity' || property === 'color' || property?.startsWith('--lyrics');
      });
      for (const animation of changes) animation.pause();
      return at.map((time) => {
        for (const animation of changes) animation.currentTime = time;
        return lines.map((index) => {
          const line = pane.querySelector(`[data-line="${index}"]`)!;
          const text = getComputedStyle(line.querySelector('.text')!);
          const words = [...line.querySelectorAll<HTMLElement>('.word')];
          return {
            ink: Number(getComputedStyle(line.querySelector('.ink')!).opacity),
            lit: text.getPropertyValue('--lyrics-lit').trim(),
            unsung: text.getPropertyValue('--lyrics-unsung').trim(),
            text: text.color,
            layered: words.length > 0 && words.every((word) => word.classList.contains('layered')),
            from: words.map((word) => Number(word.style.getPropertyValue('--from') || 'NaN')),
          };
        });
      });
    },
    { ms, lines, at },
  );
}

/** A colour of the page's, as the browser writes it. */
const colour = (page: Page, name: string) =>
  page.evaluate((name) => {
    const probe = document.body.appendChild(document.createElement('i'));
    probe.style.color = `var(${name})`;
    const { color } = getComputedStyle(probe);
    probe.remove();
    return color;
  }, name);

const style = (page: Page) =>
  pane(page).evaluate((pane) => {
    const word = getComputedStyle(pane.querySelector('.line.active .word') ?? pane.querySelector('.line.active .text')!);
    const ink = getComputedStyle(pane.querySelector('.line.active .ink')!);
    return { mask: getComputedStyle(pane).maskImage, word: word.backgroundImage, size: Number.parseFloat(word.fontSize), over: ink.transitionDuration, along: ink.transitionTimingFunction };
  });

test('on, a line’s colours change over 600 ms from what they were, and the line just sung goes as it stood', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await open(page);
  await seek(page, 4_900);
  await page.waitForTimeout(700);
  const [ink90, ink70] = [await colour(page, '--jf-ink-90'), await colour(page, '--jf-ink-70')];
  const dim = await page.evaluate(() => ['--jf-lyrics-dim', '--jf-lyrics-dim-sung'].map((name) => Number(getComputedStyle(document.documentElement).getPropertyValue(name))));
  // The song goes on to the next line's start by a seek: line 0 goes, line 1 comes.
  const [first, half, last] = await changing(page, 5_010, [0, 1], [0, 300, 600]);
  // At first both look as they did: the line coming all in ink-90 and dim, the one going bright.
  expect(first[1]).toMatchObject({ unsung: ink90, layered: true });
  expect(first[1].ink).toBeCloseTo(dim[0], 2);
  expect(first[0]).toMatchObject({ ink: 1, lit: ink90, unsung: ink70, layered: true });
  // Its words stay as sung as they were, up to the last one, which was being sung.
  expect(first[0].from.slice(0, -1).every((from) => from === 1)).toBe(true);
  expect(first[0].from.at(-1)).toBeGreaterThan(0.5);
  // Half way they are between the two looks, and at the end each is as it stays.
  expect(half[1].ink).toBeGreaterThan(dim[0] + 0.1);
  expect(half[1].ink).toBeLessThan(1);
  expect(half[0].ink).toBeLessThan(0.9);
  expect(half[0].ink).toBeGreaterThan(dim[1]);
  expect(last[1]).toMatchObject({ ink: 1, unsung: ink70 });
  expect(last[0].ink).toBeCloseTo(dim[1], 2);
  expect(last[0]).toMatchObject({ lit: ink90, unsung: ink90 });

  const { mask, word, size, over, along } = await style(page);
  expect([over, along]).toEqual(['0.6s', 'cubic-bezier(0.22, 1, 0.36, 1)']);
  expect(mask.replaceAll('calc', '')).toMatch(/24%.*76%/);
  // 0.8 em of soft edge at the end of the sung layer.
  expect(size).toBeGreaterThan(20);
  expect(word).toContain(`calc(100% - ${Number((size * 0.8).toFixed(4))}px)`);
});

test('the soft edge begins half of it before a word and ends half of it after', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await open(page);
  /** Where the middle of the soft edge is in the word being sung, from its start, in widths of the edge. */
  const middle = () =>
    pane(page).evaluate((pane) => {
      const word = pane.querySelector<HTMLElement>('.line.active .word.current')!;
      const { width } = word.getBoundingClientRect();
      const style = getComputedStyle(word);
      const edge = Number.parseFloat(style.fontSize) * 0.8;
      const layer = (width + edge) * Number(word.style.getPropertyValue('--from'));
      return { middle: (layer - edge / 2) / edge, word: width / edge, size: style.backgroundSize };
    });
  // "Morning" is sung from 1000 ms to 1660.
  await seek(page, 1_001);
  await page.waitForTimeout(100);
  const start = await middle();
  expect(start.middle).toBeCloseTo(-0.5, 1);
  await seek(page, 1_656);
  await page.waitForTimeout(100);
  const end = await middle();
  expect(end.middle).toBeCloseTo(end.word + 0.5, 1);
  // The browser draws the sung layer so wide, over all of the unsung one.
  expect(end.size).toMatch(/^calc\(.*\) 100%, 100% 100%$/);
});

test('it is a look, tried in Settings: off the change is short, the edge sharp and the fade small', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await open(page);
  await seek(page, 2_000);
  await page.waitForTimeout(700);
  if (SHOTS) await page.screenshot({ path: join(SHOTS, 'gradual-on.png') });
  await page.getByRole('button', { name: 'Back to Library' }).click();
  await nav(page, 'Settings').click();
  await page.getByRole('tab', { name: 'Appearance' }).click();
  const group = page.getByRole('region', { name: 'Lyrics', exact: true });
  const on = group.getByRole('switch', { name: /^Gradual Change/ });
  await expect(on).toBeChecked();
  // After Show Romanization, with its words.
  const names = await group.getByRole('switch').evaluateAll((all) => all.map((one) => one.closest('label')!.querySelector('.label')!.textContent));
  expect(names.indexOf('Gradual Change')).toBe(names.indexOf('Show Romanization') + 1);
  await expect(group.getByText('Lines brighten and dim gradually, words fill with a soft edge, and lines fade at the top and bottom.')).toBeVisible();
  await on.uncheck();
  const trying = page.getByRole('region', { name: 'Trying a new look.' });
  await expect(trying).toBeVisible();
  await expect(page.locator('html')).toHaveAttribute('data-lyrics', 'plain');
  await trying.getByRole('button', { name: 'Undo' }).click();
  await expect(page.locator('html')).toHaveAttribute('data-lyrics', 'gradual');
  await expect(on).toBeChecked();
  await on.uncheck();
  await trying.getByRole('button', { name: 'Keep' }).click();
  await expect(trying).toHaveCount(0);

  await page.getByRole('button', { name: 'Open Now Playing' }).click();
  await expect(pane(page)).toBeVisible();
  await page.waitForTimeout(600);
  const { mask, word, over } = await style(page);
  expect(over).toBe('0.24s');
  expect(mask.replaceAll('calc', '')).toMatch(/12%.*88%/);
  expect(word).toMatch(/calc\(100% - 0px\)|rgba?\([^)]*\) 100%/);
  if (SHOTS) await page.screenshot({ path: join(SHOTS, 'gradual-off.png') });
});

test('with Reduce Motion the whole line lights at once, over dur-1, whatever the switch says', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.setViewportSize({ width: 1440, height: 900 });
  await open(page);
  for (const lyrics_gradual of [true, false]) {
    await change(page, { lyrics_gradual });
    await seek(page, 5_100);
    await page.waitForTimeout(300);
    const words = await pane(page)
      .locator('.line.active .word')
      .evaluateAll((all) => all.map((word) => [(word as HTMLElement).style.getPropertyValue('--from'), getComputedStyle(word).animationName]));
    expect(words).toHaveLength(LINES[1].split(' ').length);
    expect(words.every(([from, moves]) => from === '1.000' && moves === 'none')).toBe(true);
    expect((await style(page)).over).toBe('0.16s');
  }
});

test('lyrics timed line by line change so, too, in the look’s highlight', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await open(page, PLAIN, 'Harbour Morning, Plainly');
  await page.evaluate(() => {
    const app = (globalThis as any).jellyfesh;
    app.look.set(JSON.parse(app.jf.resolve_look(JSON.stringify({ lyrics_highlight: 'Accent' }), 'org.example.accent')));
  });
  await seek(page, 2_000);
  await page.waitForTimeout(700);
  const [ink90, accent] = [await colour(page, '--jf-ink-90'), await colour(page, '--jf-accent-text')];
  expect(accent).not.toBe(ink90);
  const [first, half, last] = await changing(page, 5_100, [0, 1], [0, 200, 600]);
  expect([first[0].text, first[1].text]).toEqual([accent, ink90]);
  expect(half[0].text).not.toBe(accent);
  expect(half[1].text).not.toBe(ink90);
  expect([last[0].text, last[1].text]).toEqual([ink90, accent]);
});

test('the lyrics bar and the small windows have the same edge, and every line says what pressing it does', async ({ page, context }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await open(page);
  await seek(page, 2_000);
  const line = pane(page).getByRole('button', { name: LINES[1] });
  await expect(line).toHaveAccessibleDescription('Play from this line');
  await page.getByRole('button', { name: 'Back to Library' }).click();
  /** Whether the line ends in the soft edge, at its own size: it is drawn, and has its size, a moment after its place is there. */
  const soft = (where: Page) =>
    where.evaluate(() => {
      const word = document.querySelector('.bar-line .word')!;
      const style = getComputedStyle(word);
      return style.backgroundImage.includes(`calc(100% - ${Number((Number.parseFloat(style.fontSize) * 0.8).toFixed(4))}px)`);
    });
  await expect.poll(() => soft(page)).toBe(true);
  const opened = context.waitForEvent('page');
  await page.getByRole('region', { name: 'Now Playing' }).getByRole('button', { name: 'Open Mini Player' }).click();
  const mini = await opened;
  await expect(mini.locator('.bar-line .word').first()).toBeVisible();
  await expect.poll(() => soft(mini)).toBe(true);
  await change(page, { lyrics_gradual: false });
  await expect.poll(() => soft(mini)).toBe(false);
  await expect.poll(() => soft(page)).toBe(false);
});
