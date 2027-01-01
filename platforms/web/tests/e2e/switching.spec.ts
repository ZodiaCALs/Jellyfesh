// Quick switching (ADR-0045, ADR-0056): switching places and opening and closing Now Playing, each measured
// in the page from the click until the new view shows and until it has finished arriving (its entrance and
// its rows' cascade done), within budgets generous enough that a busy CI machine never fails them; and the
// movement a switch runs with, which is exact. The numbers measured are printed.

import { expect, type Page, test } from '@playwright/test';
import { nav, openAlbum, openApp, signInSubsonic, waitPlaying } from './helpers';

/** Wall-clock budgets: the switches take a fraction of these on a desktop. */
const PLACE_BUDGET_MS = 1500;
const NOW_PLAYING_BUDGET_MS = 2000;

interface Measured {
  /** From the click until the new page's heading shows. */
  shown: number;
  /** From the click until its entrance and its rows' cascade have finished. */
  settled: number;
  /** Main-thread tasks over 50 ms meanwhile, in total (Chromium's Long Tasks). */
  longTasks: number;
}

/** Clicks a place in the sidebar and waits, in the page, until its page has arrived. */
function switchTo(page: Page, place: string, heading: string): Promise<Measured> {
  return page.evaluate(
    async ({ place, heading }) => {
      const sidebar = document.querySelector('nav.sidebar');
      const button = [...(sidebar?.querySelectorAll<HTMLButtonElement>('button') ?? [])].find((b) => b.textContent?.trim() === place);
      if (!button) throw new Error(`no ${place} in the sidebar`);
      const long: number[] = [];
      const observer = new PerformanceObserver((list) => list.getEntries().forEach((e) => long.push(e.duration)));
      observer.observe({ type: 'longtask' });
      const frame = () => new Promise((resolve) => requestAnimationFrame(resolve));
      const start = performance.now();
      button.click();
      while (![...document.querySelectorAll('.route:not([inert]) h1')].some((h) => h.textContent?.trim() === heading)) {
        if (performance.now() - start > 10_000) throw new Error(`${heading} did not show`);
        await frame();
      }
      const shown = performance.now() - start;
      // Its entrance and the cascade (never the endless ones, such as a placeholder's sheen).
      const finite = (document.querySelector('.route:not([inert])')?.getAnimations({ subtree: true }) ?? []).filter(
        (a) => a.effect?.getComputedTiming().iterations !== Infinity,
      );
      await Promise.all(finite.map((a) => a.finished.catch(() => undefined)));
      const settled = performance.now() - start;
      observer.disconnect();
      return { shown, settled, longTasks: long.reduce((sum, d) => sum + d, 0) };
    },
    { place, heading },
  );
}

function median(values: number[]): number {
  const sorted = [...values].sort((a, b) => a - b);
  return sorted[Math.floor(sorted.length / 2)];
}

test('places switch within their budget, and come from where they are in the list', async ({ page }) => {
  await openApp(page);
  await signInSubsonic(page);
  const places: [string, string][] = [
    ['Albums', 'Albums'],
    ['Songs', 'Songs'],
    ['Search', 'Search'],
    ['Sources', 'Sources'],
    ['Settings', 'Settings'],
    ['Home', 'Home'],
  ];
  // Each place once first (Settings loads its code then), then three rounds measured.
  for (const [place, heading] of places) await switchTo(page, place, heading);
  const measured = new Map<string, Measured[]>();
  for (let round = 0; round < 3; round++) {
    for (const [place, heading] of places) {
      const m = await switchTo(page, place, heading);
      measured.set(place, [...(measured.get(place) ?? []), m]);
    }
  }
  for (const [place, runs] of measured) {
    const shown = median(runs.map((r) => r.shown));
    const settled = median(runs.map((r) => r.settled));
    console.log(`switch to ${place}: shown ${shown.toFixed(0)} ms, settled ${settled.toFixed(0)} ms, long tasks ${median(runs.map((r) => r.longTasks)).toFixed(0)} ms`);
    expect(settled, `${place} settles within ${PLACE_BUDGET_MS} ms`).toBeLessThan(PLACE_BUDGET_MS);
  }

  // Further down the list a page comes from 24 px below, further up from above, on the standard spring; the
  // one that is left fades out in 90 ms, in the page but out of its flow and of no use to anyone.
  const came = (place: string) =>
    page.evaluate((place) => {
      const button = [...document.querySelectorAll<HTMLButtonElement>('nav.sidebar button')].find((b) => b.textContent?.trim() === place)!;
      button.click();
      return new Promise<{ from: string; ms: number; left: { ms: number; position: string; inert: boolean } }>((resolve) =>
        requestAnimationFrame(() => {
          // (One that goes may still have been coming.)
          const of = (page: Element) => page.getAnimations().at(-1)!.effect as KeyframeEffect;
          const shown = document.querySelector('.route:not([inert])')!;
          const gone = document.querySelector('.route[inert]')!;
          resolve({
            from: String(of(shown).getKeyframes()[0].translate),
            ms: of(shown).getTiming().duration as number,
            left: {
              ms: of(gone).getTiming().duration as number,
              position: getComputedStyle(gone).position,
              inert: (gone as HTMLElement).inert,
            },
          });
        }),
      );
    }, place);
  const left = { ms: 90, position: 'absolute', inert: true };
  expect(await came('Songs')).toEqual({ from: '0px 24px', ms: 473, left });
  await expect(page.locator('.route[inert]')).toHaveCount(0);
  expect(await came('Albums')).toEqual({ from: '0px -24px', ms: 473, left });
});

test('Now Playing opens and closes within its budget', async ({ page }) => {
  await openApp(page);
  await signInSubsonic(page);
  await openAlbum(page, 'Subsonic', 'Slow Tide');
  await page.getByRole('button', { name: 'Play Morning Harbour' }).click();
  await waitPlaying(page, 'Morning Harbour');
  const opened: number[] = [];
  const closed: number[] = [];
  for (let round = 0; round < 4; round++) {
    const open = await page.evaluate(async () => {
      const start = performance.now();
      document.querySelector<HTMLButtonElement>('button[aria-label="Open Now Playing"]')?.click();
      const frame = () => new Promise((resolve) => requestAnimationFrame(resolve));
      while (!document.querySelector('.np')) {
        if (performance.now() - start > 10_000) throw new Error('Now Playing did not open');
        await frame();
      }
      // Its parts, and the artwork that flies into it.
      const parts = [...document.querySelectorAll('.np, .sky')].flatMap((part) => part.getAnimations({ subtree: true }));
      await Promise.all(parts.filter((a) => a.effect?.getComputedTiming().iterations !== Infinity).map((a) => a.finished.catch(() => undefined)));
      return performance.now() - start;
    });
    await expect(page.getByRole('dialog', { name: 'Now Playing' })).toBeVisible();
    const close = await page.evaluate(async () => {
      const start = performance.now();
      document.querySelector<HTMLButtonElement>('.np button[aria-label="Back to Library"]')?.click();
      const frame = () => new Promise((resolve) => requestAnimationFrame(resolve));
      while (document.querySelector('.np')) {
        if (performance.now() - start > 10_000) throw new Error('Now Playing did not close');
        await frame();
      }
      return performance.now() - start;
    });
    await expect(page.getByRole('dialog', { name: 'Now Playing' })).toBeHidden();
    // The first time loads what Now Playing draws; the rounds after it are measured.
    if (round > 0) {
      opened.push(open);
      closed.push(close);
    }
  }
  console.log(`Now Playing: open ${median(opened).toFixed(0)} ms, close ${median(closed).toFixed(0)} ms`);
  expect(median(opened)).toBeLessThan(NOW_PLAYING_BUDGET_MS);
  expect(median(closed)).toBeLessThan(NOW_PLAYING_BUDGET_MS);
});
