// The Lyrics pane while a song plays (docs/web.md, "How it looks"): a line keeps its layout when it
// becomes the one being sung, letter by letter; the line just sung stays the current one until the
// next begins, except in a long gap; and a click anywhere on a line plays from it, while scrolling
// and selecting text do not. The song is a generated tone with invented lines of every kind: long
// ones that wrap, a translation and a romanization, Han and Kana, Arabic and Hebrew, a second voice,
// background vocals, text without a time of its own and words in parts.

import { expect, type Locator, type Page, test } from '@playwright/test';
import { wav } from '../mock/media.mjs';
import { dropSong, openApp, settled, snapshot } from './helpers';

interface Sung {
  from: number;
  to: number;
  /** "one two" are two timed words, "won|der|ful" is one in parts, "{(ooh),}" has no time of its own. */
  text: string;
  voice?: 'v2';
  /** In Chinese: a file's translation has one language. */
  translation?: string;
  roman?: string;
  background?: string;
}

const LINES: Sung[] = [
  {
    from: 1,
    to: 3,
    text: 'Every lantern on the harbour wall remembers how the evening tide came softly over the stones',
    translation: '港口墙上的每一盏灯笼都记得傍晚的潮水如何轻轻漫过石头，一直停留到清晨，再悄悄退回海里',
  },
  {
    from: 3,
    to: 5,
    text: '夕暮れの|港に|灯りが|ともり、|波の音|だけが|静かに|響いて|いる',
    roman: 'yūgure no minato ni akari ga tomori, nami no oto dake ga shizuka ni hibiite iru',
    translation: '黄昏的港口亮起灯火，只有海浪的声音静静回响',
  },
  { from: 5, to: 7, text: '清晨把|港湾|折进|光里，|每根|绳索|都还|记得夜', roman: 'qīngchén bǎ gǎngwān zhé jìn guāng lǐ, měi gēn shéngsuǒ dōu hái jìde yè' },
  { from: 7, to: 9, text: 'ضوء الصباح يعبر المرفأ القديم ببطء نحو البحر البعيد', translation: '晨光缓缓越过旧港，向远方的大海而去' },
  { from: 9, to: 11, text: 'אור הבוקר עובר לאט על פני המים', roman: 'or haboker over leat al pnei hamayim' },
  { from: 11, to: 13, text: 'And every rope and every mast is singing of the long night', voice: 'v2' },
  { from: 13, to: 15, text: 'Slow tide, carry me', background: 'carry me, carry me home' },
  { from: 15, to: 17, text: '{(ooh),} yeah {we} wait {for the light !}' },
  { from: 17, to: 19, text: '{Nobody counts the hours}' },
  // A short gap, then a long one.
  { from: 21, to: 23, text: 'Won|der|ful night' },
  { from: 32, to: 34, text: 'Good morning, ferry' },
];
/** The lines as they read. */
const textOf = (line: Sung) => line.text.replace(/[|{}]/g, '');
const TEXTS = LINES.map(textOf);
/** With words that are held, whose letters are drawn apart (ADR-0059): of letters that stand closer to each other
 *  than alone, and of every script that swells. */
const WITH_LONG_NOTES: Sung[] = [
  ...LINES,
  { from: 34, to: 37, text: 'AWAY, To|night Wave' },
  { from: 37, to: 39, text: '夜の|歌' },
  { from: 39, to: 41, text: '등불이 켜진다' },
];

function spans(text: string, from: number, to: number): string {
  const parts = text.match(/\{[^}]*\}| |\||[^ |{}]+/g) ?? [];
  const step = (to - from) / parts.filter((part) => !/^[{ |]/.test(part)).length;
  let begin = from;
  return parts
    .map((part) => {
      if (part === ' ') return ' ';
      if (part === '|') return '';
      if (part.startsWith('{')) return part.slice(1, -1);
      const span = `<span begin="${begin.toFixed(3)}s" end="${(begin + step).toFixed(3)}s">${part}</span>`;
      begin += step;
      return span;
    })
    .join('');
}

const ttml = (lines: Sung[]) => `<?xml version="1.0" encoding="UTF-8"?>
<tt xmlns="http://www.w3.org/ns/ttml" xmlns:ttm="http://www.w3.org/ns/ttml#metadata"><head><metadata>
<ttm:agent type="person" xml:id="v1"/><ttm:agent type="person" xml:id="v2"/>
</metadata></head><body><div>
${lines.map(({ from, to, text, voice = 'v1', translation, roman, background }) => {
  const under = [
    background ? `<span ttm:role="x-bg">${spans(background, from, to)}</span>` : '',
    translation ? `<span ttm:role="x-translation" xml:lang="zh-Hans">${translation}</span>` : '',
    roman ? `<span ttm:role="x-roman">${roman}</span>` : '',
  ];
  return `<p begin="${from}s" end="${to}s" ttm:agent="${voice}">${spans(text, from, to)}${under.join('')}</p>`;
}).join('\n')}
</div></body></tt>`;
const TTML = ttml(LINES);

/** Timed line by line, with the lyrics' own marks where nobody sings: 1 s, then 6 s. */
const LRC = `[00:01.00]Morning folds the harbour into light
[00:03.00]
[00:04.00]Every rope and mast remembers night
[00:06.00]
[00:12.00]Slow tide, carry me
[00:14.00]
`;

const SONG = wav(44, 330, { sampleRate: 8000 });

const pane = (page: Page) => page.getByRole('region', { name: 'Lyrics' }).locator('.lyrics');
const line = (page: Page, index: number) => pane(page).locator(`[data-line="${index}"]`);
const current = (page: Page) => pane(page).locator('button[aria-current="true"]');

async function openLyrics(page: Page) {
  await page.getByRole('button', { name: 'Open Now Playing' }).click();
  await expect(pane(page)).toBeVisible();
  // It opens with a movement; everything after it holds still.
  await page.waitForTimeout(500);
}

/** Waits until the lines have come to rest: no cascade, and no ink still changing. */
const rest = (page: Page) =>
  expect.poll(() => pane(page).evaluate((e) => e.getAnimations({ subtree: true }).filter((a) => a.playState === 'running').length)).toBe(0);

const seek = (page: Page, ms: number) => page.evaluate((ms) => (globalThis as any).jellyfesh.player.seek(ms), ms);

async function pauseAt(page: Page, ms: number) {
  await page.evaluate(() => {
    const { player } = (globalThis as any).jellyfesh;
    if (player.playing) player.toggle();
  });
  await expect.poll(async () => (await snapshot(page)).playing).toBe(false);
  await seek(page, ms);
  await rest(page);
}

/** The same from the page, where the Lyrics pane is not shown. */
async function pauseAtFromBar(page: Page, ms: number) {
  await page.evaluate(() => (globalThis as any).jellyfesh.player.toggle());
  await expect.poll(async () => (await snapshot(page)).playing).toBe(false);
  await seek(page, ms);
}

/** Holds still what moves by transforms alone (a word that rises, a letter that swells: lyrics-look.spec.ts): what
 *  is measured is the layout. */
const holdWords = (page: Page) =>
  page.addStyleTag({ content: '.lyrics :is(.atom, .letter) { translate: none !important; scale: none !important; animation: none !important }' });

/**
 * Seeks to each of `times` and compares every line with how it stands before the first one: its
 * place in the list, its height, and every letter's place in it, to half a pixel. Answers which line
 * was the current one each time, the rows and the text of each line's main text, and what differed
 * (a few of them).
 */
function layouts(page: Page, times: number[]) {
  return pane(page).evaluate(async (pane, times) => {
    const { player } = (globalThis as any).jellyfesh;
    const frame = () => new Promise((done) => requestAnimationFrame(done));
    type Mark = [string, ...number[]];
    const measure = () =>
      [...pane.querySelectorAll<HTMLElement>('.line')].map((line) => {
        const box = line.getBoundingClientRect();
        const marks: Mark[] = [['the line', line.offsetTop, line.offsetHeight]];
        const walker = document.createTreeWalker(line, NodeFilter.SHOW_TEXT);
        const range = document.createRange();
        for (let node = walker.nextNode(); node; node = walker.nextNode()) {
          for (let i = 0; i < node.textContent!.length; i += 1) {
            range.setStart(node, i);
            range.setEnd(node, i + 1);
            const at = range.getBoundingClientRect();
            // The spaces of the page's own markup are not drawn and have no place.
            const drawn = at.width > 0 || at.height > 0;
            marks.push(drawn ? [node.textContent![i], at.left - box.left, at.top - box.top, at.width, at.height] : [node.textContent![i]]);
          }
        }
        return marks;
      });
    const same = (a: Mark | undefined, b: Mark | undefined) =>
      a?.length === b?.length && a?.every((part, i) => (i === 0 ? part === b?.[0] : Math.abs(Number(part) - Number(b?.[i])) < 0.5)) === true;
    const show = (mark: Mark | undefined) => (mark ? mark.map((part) => (typeof part === 'number' ? part.toFixed(1) : `"${part}"`)).join(' ') : 'gone');
    player.seek(0);
    await frame();
    await frame();
    const rest = measure();
    const differences: string[] = [];
    const sung: (number | null)[] = [];
    for (const ms of times) {
      player.seek(ms);
      await frame();
      await frame();
      const active = pane.querySelector<HTMLElement>('.line.active');
      sung.push(active ? Number(active.dataset.line) : null);
      measure().forEach((marks, i) => {
        for (let m = 0; m < Math.max(marks.length, rest[i].length); m += 1) {
          if (same(rest[i][m], marks[m])) continue;
          differences.push(`${ms} ms, line ${i}: ${show(rest[i][m])} is now ${show(marks[m])}`);
          break;
        }
      });
    }
    const texts = [...pane.querySelectorAll<HTMLElement>('.line .text')].map((text) => {
      const range = document.createRange();
      range.selectNodeContents(text);
      const tops = new Set([...range.getClientRects()].map((r) => Math.round((r.top + r.bottom) / 2 / 4)));
      return { text: text.textContent, rows: tops.size };
    });
    return { sung, texts, differences: differences.slice(0, 8), changed: differences.length };
  }, times);
}

/** Tries a look as Customize's own sheet does (ADR-0046), so its fonts reach the page as they do for
 *  a person, and waits until the plugin's look `shows`. */
async function tryLook(page: Page, values: Record<string, unknown>, shows: Record<string, unknown>) {
  await page.evaluate(async (values) => {
    const app = (globalThis as any).jellyfesh;
    // The build's packages are unsigned here, so Customize is unofficial (as in trial.spec.ts).
    await app.sources.host.setCommunitySwitch('accept');
    const plugin = app.sources.host.plugins.find((p: any) => p.declares('Appearance'));
    await app.trial.tryPlugin(plugin, { ...plugin.settings, ...values });
  }, values);
  await expect.poll(() => page.evaluate(() => ({ ...(globalThis as any).jellyfesh.look.value }))).toMatchObject(shows);
}

/** Tries the lyrics' own look (ADR-0059), whose weight needs Pro to be kept. */
const tryLyrics = (page: Page, change: Record<string, unknown>) =>
  page.evaluate((change) => (globalThis as any).jellyfesh.trial.trySettings((draft: any) => Object.assign(draft, change)), change);

const update = (page: Page, change: Record<string, unknown>) =>
  page.evaluate((change) => (globalThis as any).jellyfesh.settings.update((draft: any) => Object.assign(draft, change)), change);

test.describe('a line keeps its layout while it is sung', () => {
  /** Through every line from its first moment to its last, and the gaps after them. */
  const THROUGH = WITH_LONG_NOTES.flatMap(({ from, to }) => [0, 0.2, 0.5, 0.8].map((part) => Math.round((from + (to - from) * part) * 1000) + 1)).concat(
    WITH_LONG_NOTES.map(({ to }) => to * 1000 + 20),
    [20_500, 28_000, 43_000],
  );
  const MIDDLES = WITH_LONG_NOTES.map(({ from, to }) => (from + to) * 500);

  test.beforeEach(async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 900 });
    await openApp(page);
    await update(page, { show_translation: true, show_romanization: true });
    await dropSong(page, 'Every Kind of Line', SONG, { extension: 'ttml', text: ttml(WITH_LONG_NOTES) });
    await openLyrics(page);
    await pauseAt(page, 0);
    await holdWords(page);
  });

  for (const [name, width, height] of [
    ['a computer', 1440, 900],
    ['a phone', 390, 844],
  ] as const) {
    test(`on ${name}, at the start and centred`, async ({ page }) => {
      await page.setViewportSize({ width, height });
      if (width < 761) await page.getByRole('toolbar', { name: 'Now Playing views' }).getByRole('button', { name: 'Lyrics' }).click();
      await expect(pane(page)).toBeVisible();
      for (const align of ['start', 'center']) {
        await update(page, { lyrics_align: align });
        const { sung, texts, differences, changed } = await layouts(page, THROUGH);
        expect(differences, `${align}: ${changed} lines moved`).toEqual([]);
        // Every line was the current one at some time, whole, and the long ones wrap.
        expect([...new Set(sung)].filter((index) => index !== null)).toEqual(WITH_LONG_NOTES.map((_, i) => i));
        expect(texts.map((t) => t.text)).toEqual(WITH_LONG_NOTES.map(textOf));
        expect(texts[0].rows).toBeGreaterThan(1);
        expect(texts[1].rows).toBeGreaterThan(1);
        if (width < 761) for (const t of texts.slice(0, 6)) expect(t.rows, t.text ?? '').toBeGreaterThan(1);
      }
    });
  }

  test('in every size and with the look’s fonts', async ({ page }) => {
    for (const size of [0.6, 0.8, 1, 1.2, 2]) {
      await update(page, { lyrics_scale: size });
      const { differences } = await layouts(page, MIDDLES);
      expect(differences, String(size)).toEqual([]);
    }
    await update(page, { lyrics_scale: 1 });
    const fonts = new Set<string>();
    for (const [look, shows] of [
      [{ typeface: 'rounded' }, { typeface: 'Rounded', lyrics_typeface: 'Rounded' }],
      [{ typeface: 'serif' }, { typeface: 'Serif', lyrics_typeface: 'Serif' }],
      [{ typeface: 'mono', text_size: 1.15 }, { typeface: 'Mono', customized: true }],
      [{ typeface: 'IPAGothic', density: 'roomy' }, { font_family: 'IPAGothic', density: 'Roomy' }],
    ]) {
      await tryLook(page, look, shows);
      fonts.add(await line(page, 0).locator('.text').evaluate((text) => `${getComputedStyle(text).fontFamily} ${getComputedStyle(text).fontWeight}`));
      const { differences } = await layouts(page, MIDDLES);
      expect(differences, JSON.stringify(look)).toEqual([]);
    }
    expect(fonts.size).toBe(4);
    // The lyrics' own, over whatever the page has.
    for (const own of [{ lyrics_font: 'mono', lyrics_weight: 'heavy' }, { lyrics_font: 'serif', lyrics_weight: 'regular' }]) {
      await tryLyrics(page, own);
      fonts.add(await line(page, 0).locator('.text').evaluate((text) => `${getComputedStyle(text).fontFamily} ${getComputedStyle(text).fontWeight}`));
      const { differences } = await layouts(page, MIDDLES);
      expect(differences, JSON.stringify(own)).toEqual([]);
    }
    expect(fonts.size).toBe(6);
  });

  test('while it plays, frame by frame', async ({ page }) => {
    await seek(page, 2_000);
    const { frames, lines, differences } = await pane(page).evaluate(async (pane) => {
      const { player } = (globalThis as any).jellyfesh;
      /** Each line's place and height, and every run of its text in it. */
      const measure = () =>
        [...pane.querySelectorAll<HTMLElement>('.line')].map((line) => {
          const box = line.getBoundingClientRect();
          const range = document.createRange();
          range.selectNodeContents(line);
          const runs = [...range.getClientRects()].flatMap((r) => [r.left - box.left, r.top - box.top, r.width, r.height]);
          return [line.offsetTop, line.offsetHeight, ...runs];
        });
      const rest = measure();
      const differences: string[] = [];
      const lines = new Set<string>();
      let frames = 0;
      player.play();
      const until = performance.now() + 6_000;
      while (performance.now() < until) {
        await new Promise((done) => requestAnimationFrame(done));
        frames += 1;
        lines.add(pane.querySelector<HTMLElement>('.line.active')?.dataset.line ?? '');
        measure().forEach((now, i) => {
          if (now.length !== rest[i].length || now.some((v, k) => Math.abs(v - rest[i][k]) >= 0.5)) {
            differences.push(`${Math.round(player.positionMs)} ms, line ${i}`);
          }
        });
      }
      return { frames, lines: [...lines], differences: differences.slice(0, 8) };
    });
    expect(differences).toEqual([]);
    expect(frames).toBeGreaterThan(30);
    expect(lines.length).toBeGreaterThan(2);
  });
});

/** How strongly a line's ink shows (1: the current line), once it has settled. */
const ink = (line: Locator) => line.locator('.ink').evaluate((e) => Number(getComputedStyle(e).opacity));
const inks = (page: Page) => pane(page).locator('.ink').evaluateAll((all) => all.map((e) => Number(Number(getComputedStyle(e).opacity).toFixed(2))));
const scrolled = (page: Page) => pane(page).evaluate((e) => Math.round(e.scrollTop));

/** Where a line's middle stands in the pane, 0 (its top) to 1, once the lines have come to rest. */
const middle = (page: Page, index: number) =>
  line(page, index).evaluate((e) => {
    const box = e.getBoundingClientRect();
    const pane = e.closest('.lyrics')!.getBoundingClientRect();
    return (box.top + box.height / 2 - pane.top) / pane.height;
  });
/** The current line's middle rests at 38 % of the pane; one so high that its first row would fade with the lines
 *  above it, as far down as that row needs. */
const atItsPlace = (page: Page, index: number) =>
  expect
    .poll(() =>
      line(page, index).evaluate((e) => {
        const box = e.getBoundingClientRect();
        const pane = e.closest('.lyrics')!;
        const { top, height } = pane.getBoundingClientRect();
        const fade = Number.parseFloat(getComputedStyle(pane).getPropertyValue('--lyrics-fade'));
        return (box.top + box.height / 2 - top) / height - Math.max(0.38, fade + box.height / 2 / height);
      }),
    )
    .toBeCloseTo(0, 2);

test.describe('between two lines', () => {
  test('the line just sung stays the current one, and dims only in a long gap; nothing moves', async ({ page }) => {
    await openApp(page);
    await dropSong(page, 'Every Kind of Line', SONG, { extension: 'ttml', text: TTML });
    await openLyrics(page);
    await pauseAt(page, 18_000);
    await expect(current(page)).toContainText('Nobody counts the hours');
    // While line 8 is sung: the lines before it are dimmer than the ones to come.
    const sung = await inks(page);
    expect(sung[8]).toBe(1);
    expect(new Set(sung.slice(0, 8)).size).toBe(1);
    expect(new Set(sung.slice(9)).size).toBe(1);
    expect(sung[0]).toBeLessThan(sung[9]);
    expect(sung[9]).toBeLessThan(1);
    const at = await scrolled(page);
    expect(at).toBeGreaterThan(0);

    // 19 to 21 s, a short gap: exactly the same.
    await seek(page, 20_000);
    await rest(page);
    await expect(current(page)).toContainText('Nobody counts the hours');
    expect(await inks(page)).toEqual(sung);
    expect(await scrolled(page)).toBe(at);

    // 23 to 32 s, a long one without a mark: the line dims like the ones before it, where it stands.
    await seek(page, 22_900);
    await expect(current(page)).toContainText('Wonderful night');
    await rest(page);
    const before = await scrolled(page);
    await seek(page, 27_000);
    await expect(current(page)).toHaveCount(0);
    await rest(page);
    expect(await inks(page)).toEqual([...Array(10).fill(sung[0]), sung[9]]);
    expect(await scrolled(page)).toBe(before);
    await seek(page, 32_500);
    await expect(current(page)).toContainText('Good morning, ferry');
  });

  test('an instrumental the lyrics mark is dots; a short mark only ends its line', async ({ page }) => {
    await openApp(page);
    await dropSong(page, 'Marked Gaps', SONG, { extension: 'lrc', text: LRC });
    await openLyrics(page);
    await pauseAt(page, 3_500);
    // 3 to 4 s has a mark: it is neither shown nor sung.
    await expect(current(page)).toHaveText('Morning folds the harbour into light');
    await expect(pane(page).locator('button')).toHaveText([
      'Morning folds the harbour into light',
      'Every rope and mast remembers night',
      '• • •',
      'Slow tide, carry me',
    ]);
    // 6 to 12 s is an instrumental.
    await seek(page, 8_000);
    await expect(current(page)).toHaveText('• • •');
    await expect(pane(page).getByRole('button', { name: 'Instrumental' })).toHaveAttribute('aria-current', 'true');
    await expect.poll(() => ink(line(page, 2))).toBeLessThan(0.6);
    await seek(page, 12_500);
    await expect(current(page)).toHaveText('Slow tide, carry me');

    // The one-line views follow the same rule: the lyrics bar.
    await page.keyboard.press('Escape');
    const bar = page.getByRole('region', { name: 'Now Playing' }).locator('.lyric-line');
    await seek(page, 3_500);
    await expect(bar).toHaveText('Morning folds the harbour into light');
    await seek(page, 8_000);
    await expect(bar).toHaveText('• • •');
    await expect(bar.getByRole('img', { name: 'Instrumental' })).toBeVisible();
  });
});

test.describe('one line at a time', () => {
  test('the mini player keeps its parts in place while lines come and go, and shows each line whole', async ({ page }) => {
    await openApp(page);
    await dropSong(page, 'Every Kind of Line', SONG, { extension: 'ttml', text: TTML });
    await pauseAtFromBar(page, 500);
    const opened = page.context().waitForEvent('page');
    await page.getByRole('region', { name: 'Now Playing' }).getByRole('button', { name: 'Open Mini Player' }).click();
    const mini = await opened;
    const places = () =>
      mini.evaluate(() =>
        ['.title', '.artist', '.play-button', '.lyric'].map((part) => {
          const box = document.querySelector(part)!.getBoundingClientRect();
          return [box.top, box.height];
        }),
      );
    // Before the first line its row is empty, and there.
    await expect(mini.locator('.lyric')).toHaveText('');
    await settled(mini);
    const before = await places();
    const row = mini.locator('.lyric .bar-line');
    for (const [ms, text, dimmed] of [
      [2_000, TEXTS[0], false],
      [4_000, TEXTS[1], false],
      [8_000, TEXTS[3], false],
      // Text without a time of its own stays.
      [16_000, TEXTS[7], false],
      [18_000, TEXTS[8], false],
      // A short gap keeps the line, a long one dims it.
      [20_000, TEXTS[8], false],
      [27_000, TEXTS[9], true],
    ] as const) {
      await seek(page, ms);
      await expect(row).toHaveText(text);
      await expect.poll(() => row.evaluate((e) => Number(getComputedStyle(e).opacity) < 0.6)).toBe(dimmed);
      expect(await places(), `${ms} ms`).toEqual(before);
    }
  });

  test('a word to come shows none of the sung colour, in the pane and in the lyrics bar', async ({ page }) => {
    await openApp(page);
    await dropSong(page, 'Every Kind of Line', SONG, { extension: 'ttml', text: TTML });
    // Two of the four parts of "Wonderful night" are over.
    await pauseAtFromBar(page, 22_050);
    /** How much of each word and of the soft edge after it (0.8 em) the sung layer covers: 0 none, 1 all. */
    const sung = (words: Locator) =>
      words.evaluateAll((all) =>
        all.map((word) => {
          const probe = document.createElement('i');
          probe.style.cssText = 'position:absolute;height:1px';
          // The first layer's width, resolved on a box as wide as the word.
          probe.style.width = getComputedStyle(word).backgroundSize.replace(/ 100%.*$/, '');
          const holder = document.createElement('i');
          holder.style.cssText = `position:absolute;width:${word.getBoundingClientRect().width}px`;
          holder.append(probe);
          document.body.append(holder);
          const edge = Number.parseFloat(getComputedStyle(word).fontSize) * 0.8;
          const covered = probe.getBoundingClientRect().width / (holder.getBoundingClientRect().width + edge);
          holder.remove();
          return Number(Math.min(1, covered).toFixed(1));
        }),
      );
    // Both draw it from the same boxes: its words, and the space between two of them as the line's own text.
    const bar = page.getByRole('region', { name: 'Now Playing' }).locator('.lyric-line .word');
    await expect.poll(() => sung(bar)).toEqual([1, 1, 0.1, 0]);
    await openLyrics(page);
    await expect.poll(() => sung(line(page, 9).locator('.word'))).toEqual([1, 1, 0.1, 0]);
  });
});

test.describe('a click on a line plays from it', () => {
  const position = async (page: Page) => (await snapshot(page)).positionMs;

  /** Playing, a moment after `ms`. */
  async function playsFrom(page: Page, ms: number) {
    await expect.poll(async () => (await snapshot(page)).playing).toBe(true);
    const at = await position(page);
    expect(at).toBeGreaterThanOrEqual(ms - 50);
    expect(at).toBeLessThan(ms + 1_500);
  }

  async function open(page: Page) {
    await openApp(page);
    await update(page, { show_translation: true, show_romanization: true });
    await dropSong(page, 'Every Kind of Line', SONG, { extension: 'ttml', text: TTML });
    await openLyrics(page);
  }

  test('on every part of it: its text, the voices behind it, what stands under it and the room beside it', async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 900 });
    await open(page);
    for (const [index, part] of [
      [1, '.text'],
      [1, '.romanization'],
      [1, '.translation'],
      [6, '.background'],
      [0, '.translation'],
      [3, '.word >> nth=2'],
    ] as const) {
      await pauseAt(page, 3_500);
      await line(page, index).locator(part).click();
      await playsFrom(page, LINES[index].from * 1000);
    }
    // Beside a short line's text, at the very edge of its fill.
    await pauseAt(page, 14_000);
    const box = (await line(page, 7).locator('.hit').boundingBox())!;
    await page.mouse.click(box.x + box.width - 3, box.y + box.height / 2);
    await playsFrom(page, 15_000);
    // Space plays and pauses afterwards, as everywhere: the line does not keep the focus.
    await page.keyboard.press('Space');
    await expect.poll(async () => (await snapshot(page)).playing).toBe(false);
    // Where it was, which may still be the line's first moment.
    expect(await position(page)).toBeGreaterThanOrEqual(15_000);
  });

  test('not when the text was dragged over, and a second click selects a word', async ({ page }) => {
    await open(page);
    await pauseAt(page, 3_500);
    const text = (await line(page, 2).locator('.text').boundingBox())!;
    await page.mouse.move(text.x + 4, text.y + 30);
    await page.mouse.down();
    await page.mouse.move(text.x + 220, text.y + 30, { steps: 8 });
    await page.mouse.up();
    expect(await page.evaluate(() => getSelection()!.toString())).toMatch(/^清晨把港湾/);
    expect(await snapshot(page)).toMatchObject({ playing: false });
    expect(await position(page)).toBe(3_500);
    // A click lets the selection go and jumps.
    await line(page, 6).locator('.text').click();
    await playsFrom(page, 13_000);
    expect(await page.evaluate(() => getSelection()!.toString())).toBe('');
    // Two clicks: the first one jumps, the second one only selects.
    await pauseAt(page, 3_500);
    await line(page, 5).locator('.text').dblclick({ position: { x: 300, y: 20 } });
    await playsFrom(page, 11_000);
    expect((await page.evaluate(() => getSelection()!.toString())).trim()).toMatch(/^\w+$/);
  });

  test('and brings the list back, also to the line being sung', async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 900 });
    await open(page);
    await pauseAt(page, 6_000);
    await atItsPlace(page, 2);
    // Scrolled away: the list stays where the person put it.
    await pane(page).hover();
    await page.mouse.wheel(0, 500);
    await expect.poll(() => middle(page, 2)).toBeLessThan(0.1);
    const away = await scrolled(page);
    await seek(page, 6_500);
    await page.waitForTimeout(300);
    expect(await scrolled(page)).toBe(away);
    // Another line in view.
    await line(page, 6).locator('.text').click();
    await playsFrom(page, 13_000);
    await atItsPlace(page, 6);
    // The current line itself.
    await pauseAt(page, 14_000);
    await page.mouse.wheel(0, -200);
    await expect.poll(() => middle(page, 6)).toBeGreaterThan(0.5);
    await line(page, 6).locator('.text').click();
    await playsFrom(page, 13_000);
    await atItsPlace(page, 6);
  });

  test('by touch too, while a finger that scrolls does not press', async ({ browser }) => {
    const context = await browser.newContext({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });
    const page = await context.newPage();
    await openApp(page);
    await dropSong(page, 'Every Kind of Line', SONG, { extension: 'ttml', text: TTML });
    await page.getByRole('button', { name: 'Open Now Playing' }).tap();
    await page.getByRole('toolbar', { name: 'Now Playing views' }).getByRole('button', { name: 'Lyrics' }).tap();
    await expect(pane(page)).toBeVisible();
    await page.waitForTimeout(500);
    await pauseAt(page, 6_000);
    await atItsPlace(page, 2);
    // A swipe that starts on a line scrolls the list and plays nothing.
    const box = (await line(page, 3).locator('.hit').boundingBox())!;
    const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
    const touch = await context.newCDPSession(page);
    await touch.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] });
    for (let moved = 20; moved <= 260; moved += 20) {
      await touch.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: [{ x, y: y - moved }] });
    }
    await touch.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
    await expect.poll(() => middle(page, 2)).toBeLessThan(0.1);
    expect(await snapshot(page)).toMatchObject({ playing: false });
    expect(await position(page)).toBe(6_000);
    // A tap plays from the line, on its translation as well, and leaves no fill behind.
    await line(page, 5).locator('.text').tap();
    await playsFrom(page, 11_000);
    await atItsPlace(page, 5);
    await expect(line(page, 5).locator('.hit')).toHaveCSS('background-color', 'rgba(0, 0, 0, 0)');
    await pauseAt(page, 6_000);
    await line(page, 3).locator('.translation').tap();
    await playsFrom(page, 7_000);
    await context.close();
  });

  test('with the keyboard: Tab goes from line to line, Enter and Space play', async ({ page }) => {
    await open(page);
    await pauseAt(page, 3_500);
    await line(page, 2).locator('button').focus();
    await page.keyboard.press('Tab');
    const third = line(page, 3).locator('button');
    await expect(third).toBeFocused();
    // The focus shows as the ring every control has.
    expect(await third.evaluate((e) => e.matches(':focus-visible') && getComputedStyle(e).boxShadow)).not.toBe('none');
    await page.keyboard.press('Enter');
    await playsFrom(page, 7_000);
    await atItsPlace(page, 3);
    // It keeps the focus, so the next line is one Tab away.
    await expect(third).toBeFocused();
    await page.keyboard.press('Tab');
    await pauseAt(page, 3_500);
    await page.keyboard.press('Space');
    await playsFrom(page, 9_000);
  });

  test('pointing at a line fills it softly and moves nothing, in light and dark', async ({ page }) => {
    await open(page);
    for (const appearance of ['light', 'dark']) {
      await update(page, { appearance });
      await page.mouse.move(2, 2);
      await pauseAt(page, 5_500);
      const third = line(page, 3);
      const hit = third.locator('button');
      await rest(page);
      const look = () =>
        hit.evaluate((e) => {
          const style = getComputedStyle(e);
          const probe = document.createElement('i');
          probe.style.background = 'var(--jf-fill-hover)';
          e.append(probe);
          const fill = getComputedStyle(probe).backgroundColor;
          probe.remove();
          const box = e.getBoundingClientRect();
          const text = e.querySelector('.text')!.getBoundingClientRect();
          return {
            background: style.backgroundColor,
            filled: style.backgroundColor === fill,
            cursor: style.cursor,
            radius: Number.parseFloat(style.borderRadius),
            ink: Number(getComputedStyle(e.querySelector('.ink')!).opacity),
            text: [text.left, text.top, text.width, text.height],
            // The fill reaches past the text on every side.
            around: [text.left - box.left, text.top - box.top, box.right - text.right, box.bottom - text.bottom].every((room) => room >= 4),
          };
        });
      const plain = await look();
      expect(plain.background, appearance).toBe('rgba(0, 0, 0, 0)');
      await third.locator('.translation').hover();
      await expect.poll(async () => (await look()).filled, appearance).toBe(true);
      await rest(page);
      const pointed = await look();
      expect(pointed).toMatchObject({ cursor: 'pointer', radius: 12, around: true, text: plain.text });
      // A small brightening, still short of the current line.
      expect(pointed.ink).toBeGreaterThan(plain.ink + 0.05);
      expect(pointed.ink).toBeLessThan(0.95);
      // The current line has the fill too, and is already bright.
      await line(page, 2).locator('.text').hover();
      await expect(line(page, 2).locator('button')).not.toHaveCSS('background-color', 'rgba(0, 0, 0, 0)');
      expect(await ink(line(page, 2))).toBe(1);
    }
  });

  test('lyrics without times are text: no buttons, and a click plays nothing', async ({ page }) => {
    await openApp(page);
    const text = '<tt xmlns="http://www.w3.org/ns/ttml"><body><div><p>Morning folds the harbour into light</p><p>Slow tide, carry me</p></div></body></tt>';
    await dropSong(page, 'Plain Words', SONG, { extension: 'ttml', text });
    await openLyrics(page);
    await pauseAt(page, 5_000);
    await expect(line(page, 1)).toHaveText('Slow tide, carry me');
    await expect(pane(page).locator('.line button')).toHaveCount(0);
    await line(page, 1).locator('.text').click();
    await line(page, 1).locator('.text').hover();
    await expect(line(page, 1).locator('.hit')).toHaveCSS('background-color', 'rgba(0, 0, 0, 0)');
    await expect(line(page, 1).locator('.hit')).not.toHaveCSS('cursor', 'pointer');
    expect(await snapshot(page)).toMatchObject({ playing: false, positionMs: 5_000 });
    // The list itself takes the focus, so the keys scroll it.
    await expect(pane(page)).toHaveAttribute('tabindex', '0');
  });
});
