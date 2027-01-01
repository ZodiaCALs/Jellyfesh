// Movement (docs/web.md, "Movement"; ADR-0056): the aurora drifts only while music plays; lists come in one
// after another and covers fly into the page they open and back; a movement turns round from where it is and
// holds up no click; Animations has Lively, Calm and Off, and less movement asked for only fades. The ?e2e page
// keeps the aurora still (so other tests do not depend on time); the first test lets it move.

import { type CDPSession, expect, type Page, test } from '@playwright/test';
import { nav, openAlbum, openApp, signInSubsonic, waitPlaying } from './helpers';

/** The aurora layer's drift (body::before), as the browser runs it, or null when it has none. */
function aurora(page: Page): Promise<string | null> {
  return page.evaluate(() => {
    const drift = document
      .getAnimations()
      .find((a) => (a.effect as KeyframeEffect | null)?.pseudoElement === '::before' && (a.effect as KeyframeEffect).target === document.body);
    return drift?.playState ?? null;
  });
}

async function letItMove(page: Page) {
  await page.evaluate(() => delete document.documentElement.dataset.ambient);
}

async function set(page: Page, change: Record<string, unknown>) {
  await page.evaluate((change) => (globalThis as any).jellyfesh.settings.update((d: any) => Object.assign(d, change)), change);
}

/** One movement the page's script started. */
interface Moved {
  /** What moves: its classes, without the styles' own. */
  what: string;
  /** Its first keyframes together: where it comes from. */
  from: Record<string, string | number>;
  /** Whether it goes anywhere, or only fades. */
  travels: boolean;
  delay: number;
  duration: number;
}

/** Notes every movement from now on (Web Animations the page starts on its elements). */
async function watch(page: Page) {
  await page.evaluate(() => {
    const moved = ((globalThis as any).moved = [] as unknown[]);
    const animate = Element.prototype.animate;
    Element.prototype.animate = function (frames, options) {
      const list = Array.isArray(frames) ? (frames as Keyframe[]) : [];
      const at = (place: 0 | 1) => {
        const last = list.length - 1;
        const { easing: _, offset: __, ...rest } = Object.assign(
          {},
          ...list.filter((frame, index) => (frame.offset ?? (index === 0 ? 0 : index === last ? 1 : 0.5)) === place),
        );
        return rest;
      };
      const [from, to] = [at(0), at(1)];
      const travels = ['translate', 'scale', 'transform'].some((key) => from[key] !== to[key]);
      const what = [...this.classList].filter((name) => !name.startsWith('svelte-')).join('.');
      const { delay = 0, duration = 0 } = typeof options === 'object' ? options : {};
      if (Number(duration) > 0) moved.push({ what, from, travels, delay, duration });
      return animate.call(this, frames, options);
    };
  });
}

/** What moved since the last look. */
function moved(page: Page): Promise<Moved[]> {
  return page.evaluate(() => (globalThis as any).moved.splice(0) as Moved[]);
}

/** Holds the clock of everything that moves, and lets a movement be looked at where it is. */
async function clock(page: Page): Promise<CDPSession> {
  const session = await page.context().newCDPSession(page);
  await session.send('Animation.enable');
  return session;
}

function boxOf(page: Page, selector: string) {
  return page.evaluate((selector) => {
    const { x, y, width } = document.querySelector(selector)!.getBoundingClientRect();
    return { x, y, width };
  }, selector);
}

/** Opens the mock server's two albums in a grid. */
async function openRecentlyAdded(page: Page) {
  await nav(page, 'Home').click();
  await page.getByRole('region', { name: 'Subsonic' }).getByRole('button', { name: 'Open Albums' }).click();
  await page.getByRole('button', { name: 'Open Recently added' }).click();
  await expect(page.getByRole('button', { name: 'Open Slow Tide' })).toBeVisible();
}

test('the aurora drifts while music plays, and rests when it stops', async ({ page }) => {
  await openApp(page);
  await letItMove(page);
  await signInSubsonic(page);
  expect(await aurora(page)).toBe('paused');
  await openAlbum(page, 'Subsonic', 'Slow Tide');
  await page.getByRole('button', { name: 'Play Morning Harbour' }).click();
  await waitPlaying(page, 'Morning Harbour');
  await expect.poll(() => aurora(page)).toBe('running');
  await page.evaluate(() => (globalThis as any).jellyfesh.player.pause());
  await expect.poll(() => aurora(page)).toBe('paused');
  // Reduce Motion and Transparency: no drift at all, nor with Animations off.
  await set(page, { reduce_effects: true });
  await expect.poll(() => aurora(page)).toBeNull();
  await set(page, { reduce_effects: false, animations: 'off' });
  await expect.poll(() => aurora(page)).toBeNull();
});

test('covers come in one after another, and fly into their page and back', async ({ page }) => {
  await openApp(page);
  await signInSubsonic(page);
  await watch(page);
  await openRecentlyAdded(page);
  const cards = (await moved(page)).filter(({ what }) => what === 'card').slice(-2);
  expect(cards.map(({ from, delay }) => ({ from, delay }))).toEqual([
    { from: { translate: '0px 16px', scale: '0.97', opacity: 0 }, delay: 0 },
    { from: { translate: '0px 16px', scale: '0.97', opacity: 0 }, delay: 24 },
  ]);

  // From its cover the album's page is there at once, and the cover flies into it: its names and buttons come
  // one after another, and the page itself does not come in beside that.
  await page.getByRole('button', { name: 'Open Slow Tide' }).click();
  await expect(page.getByRole('heading', { name: 'Slow Tide', level: 1 })).toBeVisible();
  const opened = await moved(page);
  expect(opened.filter(({ what }) => what === 'flight')).toHaveLength(1);
  expect(opened.filter(({ what, from }) => what === 'route' && Number(from.opacity) === 0)).toEqual([]);
  const names = opened.filter(({ from }) => from.translate === '0px 20px');
  expect(names.length).toBeGreaterThanOrEqual(3);
  expect(names.map(({ delay }) => delay)).toEqual(names.map((_, at) => at * 40));
  // It has landed: its copy is gone, and the page's own artwork shows.
  await expect(page.locator('.flight')).toHaveCount(0);
  await expect(page.locator('.route:not([inert]) .hero-art')).toBeVisible();

  // Back, it flies to its card, and no list comes in again.
  await page.goBack();
  await expect(page.getByRole('button', { name: 'Open Slow Tide' })).toBeVisible();
  const back = await moved(page);
  expect(back.filter(({ what }) => what === 'flight')).toHaveLength(1);
  expect(back.filter(({ what }) => what === 'card')).toEqual([]);
  await expect(page.locator('.flight')).toHaveCount(0);
  await expect(page.locator('.route:not([inert]) .card .cover').first()).toBeVisible();

  // Less movement asked for: the pages only fade, and nothing flies.
  for (const ask of ['setting', 'system'] as const) {
    if (ask === 'setting') await set(page, { reduce_effects: true });
    else await page.emulateMedia({ reducedMotion: 'reduce' });
    await expect(page.locator('html')).toHaveAttribute('data-movement', 'fades');
    await moved(page);
    await page.getByRole('button', { name: 'Open Slow Tide' }).click();
    await expect(page.getByRole('heading', { name: 'Slow Tide', level: 1 })).toBeVisible();
    await page.goBack();
    await expect(page.getByRole('button', { name: 'Open Slow Tide' })).toBeVisible();
    const faded = await moved(page);
    expect(faded.length).toBeGreaterThanOrEqual(2);
    for (const { what, travels, duration } of faded) {
      expect(travels, what).toBe(false);
      expect(duration, what).toBeLessThanOrEqual(160);
    }
    if (ask === 'setting') await set(page, { reduce_effects: false });
    else await page.emulateMedia({ reducedMotion: 'no-preference' });
  }

  // Calm: the page comes from 8 px below. Off: at once.
  await set(page, { animations: 'calm' });
  await moved(page);
  await page.getByRole('button', { name: 'Open Slow Tide' }).click();
  await expect(page.getByRole('heading', { name: 'Slow Tide', level: 1 })).toBeVisible();
  const calm = (await moved(page)).filter(({ travels }) => travels);
  expect(calm.map(({ what, from }) => [what, from])).toEqual([['route', { translate: '0px 8px', scale: '1', opacity: 0 }]]);
  await expect(page.locator('.route[inert]')).toHaveCount(0);
  await set(page, { animations: 'off' });
  await moved(page);
  await page.goBack();
  await expect(page.getByRole('button', { name: 'Open Slow Tide' })).toBeVisible();
  await nav(page, 'Songs').click();
  await expect(page.getByRole('heading', { name: 'Songs', level: 1 })).toBeVisible();
  expect(await moved(page)).toEqual([]);
});

test('a movement turns round from where it is', async ({ page }) => {
  await openApp(page);
  await signInSubsonic(page);
  await openRecentlyAdded(page);
  await page.waitForTimeout(700);
  const session = await clock(page);
  const rate = (playbackRate: number) => session.send('Animation.setPlaybackRate', { playbackRate });
  await rate(0);
  await page.getByRole('button', { name: 'Open Paper Lanterns' }).click();
  await expect(page.locator('.flight')).toHaveCount(1);
  const start = await boxOf(page, '.flight');
  await page.evaluate(() => {
    for (const animation of document.getAnimations()) animation.currentTime = 90;
    (document.querySelector('.flight') as HTMLElement).dataset.first = '';
  });
  const midway = await boxOf(page, '.flight');
  expect(Math.abs(midway.x - start.x) + Math.abs(midway.y - start.y)).toBeGreaterThan(20);
  // Back at once: a new flight, which starts where the first one was.
  await page.goBack();
  await expect(page.locator('.flight:not([data-first])')).toHaveCount(1);
  const turned = await boxOf(page, '.flight');
  for (const key of ['x', 'y', 'width'] as const) expect(turned[key], key).toBeCloseTo(midway[key], 0);
  // The page it comes back to had not gone yet, set aside where it stood: it shows anew, in its place.
  const shown = page.locator('.route:not([inert])');
  await expect(shown).toHaveCount(1);
  expect(await shown.evaluate((route) => [getComputedStyle(route).position, route.style.width])).toEqual(['static', '']);
  await rate(1);
  await expect(page.locator('.flight')).toHaveCount(0);
  await expect(page.locator('.route')).toHaveCount(1);

  // So does a place's mark: pressed again on its way, it goes on from there.
  const mark = (place: string) => page.evaluate((place) => {
    const button = [...document.querySelectorAll('nav.sidebar button')].find((b) => b.textContent?.trim() === place)!;
    const glide = button.getAnimations({ subtree: true }).find((a) => (a.effect as KeyframeEffect).pseudoElement === '::before');
    return { time: glide?.currentTime ?? null, from: (glide?.effect as KeyframeEffect | undefined)?.getKeyframes()[0].transform ?? null };
  }, place);
  await nav(page, 'Home').click();
  await page.waitForTimeout(700);
  await rate(0);
  await nav(page, 'Songs').click();
  // Four rows of the sidebar further up.
  const whole = /translate\(0px, (-?[\d.]+)px\)/.exec(String((await mark('Songs')).from))!;
  expect(Number(whole[1])).toBeLessThan(-120);
  await page.evaluate(() => {
    for (const animation of document.getAnimations()) animation.currentTime = 100;
  });
  await nav(page, 'Home').click();
  const back = /translate\(0px, (-?[\d.]+)px\)/.exec(String((await mark('Home')).from))!;
  expect(Number(back[1])).toBeGreaterThan(40);
  expect(Number(back[1])).toBeLessThan(-Number(whole[1]) - 10);
  await rate(1);
});

test('nothing waits for a movement', async ({ page }) => {
  await openApp(page);
  await signInSubsonic(page);
  await openAlbum(page, 'Subsonic', 'Slow Tide');
  await page.getByRole('button', { name: 'Play Morning Harbour' }).click();
  await waitPlaying(page, 'Morning Harbour');
  await openRecentlyAdded(page);
  const session = await clock(page);
  // With the clock held, nothing that moves gets anywhere: the page is there all the same.
  await session.send('Animation.setPlaybackRate', { playbackRate: 0 });
  await page.getByRole('button', { name: 'Open Slow Tide' }).click();
  await page.getByRole('button', { name: 'Play Rope and Mast' }).click();
  await page.getByRole('button', { name: 'Open Now Playing' }).click();
  const stage = page.getByRole('dialog', { name: 'Now Playing' });
  await stage.getByRole('button', { name: 'Queue', exact: true }).click();
  await expect(stage.getByRole('region', { name: 'Queue' })).toBeVisible();
  await stage.getByRole('button', { name: 'Back to Library' }).click();
  await expect(page.locator('.shell')).not.toHaveAttribute('inert');
  // The page under it takes the next click, not what fades over it.
  await page.locator('.route:not([inert]) .head').getByRole('button', { name: 'More for Slow Tide' }).click();
  await page.getByRole('menuitem', { name: 'Add to Playlist…' }).click();
  const sheet = page.getByRole('dialog', { name: 'Add to Playlist' });
  await sheet.getByRole('button', { name: 'Close' }).click();
  await nav(page, 'Settings').click();
  await page.getByRole('tab', { name: 'Playback' }).click();
  await page.getByRole('switch', { name: 'Crossfade' }).check();
  await expect(page.getByRole('slider', { name: 'Length' })).toBeVisible();
  await session.send('Animation.setPlaybackRate', { playbackRate: 1 });
});

test('Settings has Animations, and says why they only fade', async ({ page }) => {
  await openApp(page);
  await nav(page, 'Settings').click();
  const group = page.getByRole('region', { name: 'Animations' });
  await expect(group.getByRole('radio', { name: 'Lively' })).toBeChecked();
  await expect(group.getByText('Lively is springy, Calm is soft and short, and Off changes everything at once.')).toBeVisible();
  await expect(page.locator('html')).toHaveAttribute('data-movement', 'lively');
  // At once: there is nothing to keep or undo.
  await group.getByRole('radio', { name: 'Calm' }).check();
  await expect(page.locator('html')).toHaveAttribute('data-movement', 'calm');
  await expect(page.getByRole('region', { name: 'Trying a new look.' })).toBeHidden();
  const opening = group.getByRole('switch', { name: 'Opening Animation' });
  await expect(opening).toBeEnabled();

  await set(page, { reduce_effects: true });
  await expect(group.getByText('Reduce Motion and Transparency is on, so Jellyfesh only fades.')).toBeVisible();
  // The system's wish is named first.
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await expect(group.getByText('Your system asks for less movement, so Jellyfesh only fades.')).toBeVisible();
  await expect(page.locator('html')).toHaveAttribute('data-movement', 'fades');

  await group.getByRole('radio', { name: 'Off' }).check();
  await expect(page.locator('html')).toHaveAttribute('data-movement', 'none');
  await expect(group.getByText('Lively is springy, Calm is soft and short, and Off changes everything at once.')).toBeVisible();
  // The opening animation is off with them, and its own switch stays as it was.
  await expect(opening).toBeDisabled();
  await expect(opening).toBeChecked();
  expect(await page.evaluate(() => JSON.parse(localStorage.getItem('jf.settings')!))).toMatchObject({ animations: 'off', opening_animation: true });
  await page.goto('./?e2e&opening');
  await expect(page.getByRole('heading', { name: 'Home', level: 1 })).toBeVisible();
  expect(await page.evaluate(() => (globalThis as any).jfOpening.playing())).toBe(false);
});

test('a heart given by a press grows, and the next song’s is simply there', async ({ page }) => {
  await openApp(page);
  await signInSubsonic(page);
  await openAlbum(page, 'Subsonic', 'Slow Tide');
  await page.getByRole('button', { name: 'Play Rope and Mast' }).click();
  await waitPlaying(page, 'Rope and Mast');
  const bar = page.getByRole('region', { name: 'Now Playing' });
  const heart = bar.locator('.heart');
  await expect(heart).toBeVisible();
  const on = () => heart.evaluate((button) => button.classList.contains('on'));
  const was = await on();
  await watch(page);
  const pops = async () => (await moved(page)).filter(({ what }) => what.startsWith('glyph')).length;
  await heart.click();
  await expect.poll(on).toBe(!was);
  // The one that was pressed, and not the same song's in the list.
  expect(await pops()).toBe(1);
  await heart.click();
  await expect.poll(on).toBe(was);
  expect(await pops()).toBe(1);
  await page.evaluate(() => (globalThis as any).jellyfesh.player.next());
  await expect(bar).toContainText('Lanterns');
  await page.waitForTimeout(200);
  expect(await pops()).toBe(0);
});

test('on a phone a sheet lies at the lower edge, and goes with the finger that pulls it', async ({ browser }) => {
  const context = await browser.newContext({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });
  const page = await context.newPage();
  try {
    await openApp(page);
    await nav(page, 'Settings').click();
    await page.getByRole('tab', { name: 'About' }).click();
    const session = await page.context().newCDPSession(page);
    const sheet = page.getByRole('dialog', { name: 'Welcome to Jellyfesh' });
    const top = () => sheet.evaluate((element) => Math.round(element.getBoundingClientRect().top));
    const touch = (type: 'touchStart' | 'touchMove' | 'touchEnd', y?: number) =>
      session.send('Input.dispatchTouchEvent', { type, touchPoints: y === undefined ? [] : [{ x: 120, y }] });

    await page.getByRole('button', { name: 'Welcome Guide…' }).click();
    await expect(sheet).toBeVisible();
    await expect.poll(() => sheet.evaluate((element) => element.getAnimations().length)).toBe(0);
    const rest = await top();
    const { bottom, width } = await sheet.evaluate((element) => element.getBoundingClientRect());
    // As wide as the window, and past its lower edge.
    expect(width).toBe(390);
    expect(bottom).toBeGreaterThanOrEqual(844);

    // Pulled a little and let go, it comes back up.
    await touch('touchStart', rest + 30);
    await touch('touchMove', rest + 60);
    await touch('touchMove', rest + 90);
    await expect.poll(top).toBe(rest + 60);
    await page.waitForTimeout(80);
    await touch('touchMove', rest + 90);
    await touch('touchEnd');
    await expect.poll(top).toBe(rest);
    await expect(sheet).toBeVisible();

    // Pulled far down, it goes.
    await touch('touchStart', rest + 30);
    for (let y = rest + 60; y <= rest + 400; y += 40) await touch('touchMove', Math.min(840, y));
    await touch('touchEnd');
    await expect(sheet).toBeHidden();
    await expect(page.getByRole('tab', { name: 'About' })).toBeEnabled();
  } finally {
    await context.close();
  }
});
