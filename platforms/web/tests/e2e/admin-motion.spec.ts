// How the owner's control panel moves (website/admin/motion.js, ADR-0056, docs/ui.md "Movement"), by the
// plan rather than by pictures: what moves after a click, how far and how long; that only opacity and
// transforms do; that the new page takes clicks and keys at once and a second click turns everything
// round; that a list comes in once; that going back leads to where one was; and that with less movement
// nothing travels.

import { expect, type Page, test } from '@playwright/test';
import { ADMIN, blockEverything, DEPLOYED, device, type FakeServer, fakeGitHub, fakeServer, sample, sampleAccounts, signIn } from './admin-fakes';
import { dialog, goTo, heading, message, row, sayYes } from './admin-page';

let server: FakeServer;
let hash: Awaited<ReturnType<typeof sample>>;
let ids: Awaited<ReturnType<typeof sampleAccounts>>;

/** What the plan is, just after `change`: every movement on the page, its first state, how long it takes
 * and what it is of. */
async function plan(page: Page, change: string) {
  return page.evaluate(async (selector) => {
    (document.querySelector(selector) as HTMLElement).click();
    // The address changes the page a moment after the click.
    await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
    return document.getAnimations().map((animation) => {
      const effect = animation.effect as KeyframeEffect;
      const node = effect.target as HTMLElement;
      const [first, ...rest] = effect.getKeyframes();
      const { duration, delay } = effect.getTiming();
      return {
        of: effect.pseudoElement ?? node.dataset.move ?? (node.classList.contains('view') ? 'view' : node.classList.contains('left') ? 'left' : node.tagName),
        changes: Object.keys(first).filter((name) => !['offset', 'computedOffset', 'easing', 'composite'].includes(name)),
        from: { opacity: first.opacity, transform: first.transform },
        to: { opacity: rest.at(-1)?.opacity, transform: rest.at(-1)?.transform },
        duration: Number(duration),
        delay: Number(delay),
        css: animation instanceof CSSTransition,
      };
    });
  }, change);
}
const nav = (name: string) => `#nav [data-page="${name}"]`;
const of = (found: Awaited<ReturnType<typeof plan>>, what: string, change: string) => found.find((one) => one.of === what && one.changes.includes(change));
/** Everything has come to rest. */
const atRest = (page: Page) => expect.poll(() => page.evaluate(() => document.getAnimations().filter((a) => a.effect!.getTiming().iterations !== Infinity).length + document.querySelectorAll('#leaving > *').length)).toBe(0);

async function open(page: Page, address = '#/overview') {
  await page.goto(`${ADMIN}${address}`);
  await signIn(page);
  await page.waitForLoadState('networkidle');
  await atRest(page);
}

test.beforeEach(async ({ page }) => {
  await blockEverything(page);
  const github = await fakeGitHub(page);
  server = await fakeServer(page, { url: DEPLOYED, github });
  hash = await sample(github, server, { named: true });
  ids = await sampleAccounts(server, hash);
});

test('a page comes from where its place is, the one before fades out, and the mark glides along', async ({ page }) => {
  await open(page);
  // Further down the navigation: from below.
  const down = await plan(page, nav('codes'));
  expect(of(down, 'view', 'transform')).toMatchObject({ from: { transform: 'translateY(24px)' }, to: { transform: 'none' }, duration: 473 });
  expect(of(down, 'view', 'opacity')).toMatchObject({ from: { opacity: '0' }, duration: 140 });
  expect(of(down, 'left', 'opacity')).toMatchObject({ to: { opacity: '0' }, duration: 90 });
  expect(of(down, 'mark:place', 'transform')!.from.transform).toMatch(/^translate\(0px, -4\d(\.\d+)?px\) scaleX\(1\)$/);
  // The new page is there, with the focus on its title, and the old one is nobody's to click or to hear.
  await expect(heading(page, 'Codes')).toBeFocused();
  await atRest(page);
  // Further up: from above.
  const up = await plan(page, nav('overview'));
  expect(of(up, 'view', 'transform')!.from.transform).toBe('translateY(-24px)');
  await atRest(page);
  // Nothing but opacity and transforms moves (a CSS transition may change a colour).
  for (const one of [...down, ...up]) if (!one.css) expect(one.changes.every((name) => name === 'opacity' || name === 'transform'), JSON.stringify(one)).toBe(true);
  for (const one of [...down, ...up]) expect(one.duration + one.delay).toBeLessThanOrEqual(473 + 13 * 24);
});

test('a click counts from the first frame, and a second one turns the movement round', async ({ page }) => {
  await open(page);
  const went = await page.evaluate(async () => {
    const frame = () => new Promise((resolve) => requestAnimationFrame(resolve));
    const press = (name: string) => (document.querySelector(`#nav [data-page="${name}"]`) as HTMLElement).click();
    press('codes');
    await frame();
    await frame();
    // The new page is on its way: its button is the one under the pointer, and works.
    const button = document.getElementById('new-code')!;
    const box = button.getBoundingClientRect();
    const under = document.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2)?.closest('button');
    const moving = document.querySelector('.view')!.getAnimations().length;
    press('sessions');
    await frame();
    await frame();
    const views = document.querySelectorAll('#page > .view').length;
    const title = document.getElementById('page-title')!.textContent;
    return { under: under === button, moving: moving > 0, views, title, ids: [...document.querySelectorAll('#leaving [id]')].length, hidden: document.getElementById('leaving')!.inert };
  });
  expect(went).toEqual({ under: true, moving: true, views: 1, title: 'Sessions', ids: 0, hidden: true });
  await expect(heading(page, 'Sessions')).toBeVisible();
  await atRest(page);
});

test('a list comes in row after row once; going back leads to where it was', async ({ page }) => {
  for (let i = 0; i < 60; i++) device(server, hash.noah, { device: (0x1000 + i).toString(16).padStart(32, '0'), model: `Studio ${i + 1}` });
  await open(page);
  const first = await plan(page, nav('codes'));
  const rows = first.filter((one) => one.of.startsWith('row:codes/') && one.changes.includes('transform'));
  expect(rows.length).toBe(6);
  expect(rows.map((one) => one.delay).sort((a, b) => a - b)).toEqual([0, 24, 48, 72, 96, 120]);
  expect(rows[0].from.transform).toBe('translateY(16px)');
  await atRest(page);
  // Again, and from a code's page back: the rows are simply there.
  await goTo(page, 'Overview');
  await atRest(page);
  const again = await plan(page, nav('codes'));
  expect(again.filter((one) => one.of.startsWith('row:codes/'))).toEqual([]);
  await atRest(page);
  await page.setViewportSize({ width: 1280, height: 360 });
  const code = page.getByRole('link', { name: /^First tester/ });
  await code.scrollIntoViewIfNeeded();
  const before = await page.evaluate(() => scrollY);
  expect(before).toBeGreaterThan(40);
  // Opened from a row: from below. Back: from above, at the same place, with the focus on the row.
  const opened = await plan(page, '.over-row[href$="' + hash.old + '"]');
  expect(of(opened, 'view', 'transform')!.from.transform).toBe('translateY(24px)');
  await expect(heading(page, 'Code for First tester')).toBeFocused();
  expect(await page.evaluate(() => scrollY)).toBe(0);
  await atRest(page);
  const back = await plan(page, '.back');
  expect(of(back, 'view', 'transform')!.from.transform).toBe('translateY(-24px)');
  expect(back.filter((one) => one.of.startsWith('row:codes/'))).toEqual([]);
  expect(await page.evaluate(() => scrollY)).toBe(before);
  await expect(code).toBeFocused();
});

test('a section comes from the side of its tab; rows, switches and numbers go from what they were', async ({ page }) => {
  await open(page, '#/activity');
  const later = await plan(page, '#activity-days-90');
  expect(of(later, 'part:period', 'transform')).toMatchObject({ from: { transform: 'translateX(32px)' }, duration: 473 });
  expect(of(later, 'left', 'transform')!.to.transform).toBe('translateX(-16px)');
  expect(of(later, 'mark:activity-days', 'transform')!.from.transform).toMatch(/^translate\(-\d/);
  await atRest(page);
  const earlier = await plan(page, '#activity-days-7');
  expect(of(earlier, 'part:period', 'transform')!.from.transform).toBe('translateX(-32px)');
  await atRest(page);

  // Sorting: the rows glide to their new places, and those that a filter leaves out fade where they were.
  await goTo(page, 'Accounts');
  await atRest(page);
  await page.getByRole('combobox', { name: 'Sort' }).selectOption({ label: 'Name' });
  const gliding = await page.evaluate(() => document.getAnimations().filter((a) => ((a.effect as KeyframeEffect).target as HTMLElement).dataset.move?.startsWith('row:accounts/')).length);
  expect(gliding).toBeGreaterThan(2);
  await atRest(page);
  const filtered = await plan(page, '#accounts-show-pro');
  expect(filtered.filter((one) => one.of === 'left')).toHaveLength(3);
  await atRest(page);

  // A switch: its knob goes on from where it is when the page is drawn again.
  await page.getByRole('link', { name: 'mio@example.com' }).click();
  await atRest(page);
  const knob = () => page.locator('.gives .track i').evaluate((node) => Math.round(node.getBoundingClientRect().left - node.parentElement!.getBoundingClientRect().left));
  expect(await knob()).toBe(21);
  await page.getByRole('switch', { name: 'Give It Jellyfesh Pro' }).uncheck();
  await expect(message(page)).toContainText('Pro is off');
  await atRest(page);
  expect(await knob()).toBe(3);

  // A number runs to what it is now.
  await goTo(page, 'Overview');
  const active = page.locator('.tile').filter({ hasText: 'Signed-In Devices' }).locator('.tile-value');
  await expect(active).toHaveText('14');
  for (const list of server.devices.values()) for (const one of list) if (one.state === 'active') one.state = 'signed_out';
  await page.getByRole('button', { name: 'Reload' }).click();
  await expect(active).toHaveText('0');
});

test('a dialog rises and goes, a message drops in, and a row that is gone leaves its place', async ({ page }) => {
  await open(page, `#/accounts/${ids.mio}`);
  await page.locator('#new-password').focus();
  const rising = await plan(page, '#new-password');
  expect(rising.find((one) => one.of === 'DIALOG' && one.changes.includes('transform'))!.from.transform).toBe('translateY(16px) scale(0.92)');
  await atRest(page);
  // Closed, it is no dialog any more: what fades away takes no keys and no clicks.
  await page.keyboard.press('Escape');
  const gone = await page.evaluate(() => ({ dialogs: document.querySelectorAll('dialog').length, pictures: document.querySelectorAll('#leaving .sheet').length, focus: document.activeElement?.id }));
  expect(gone).toMatchObject({ dialogs: 0, focus: 'new-password' });
  expect(gone.pictures).toBeLessThanOrEqual(1);
  await atRest(page);
  await page.getByRole('button', { name: /^Sign Out Google Pixel 10/ }).click();
  await sayYes(page, 'Sign Out');
  await expect(message(page)).toContainText('Signed out: Google Pixel 10');
  await expect(row(page, 'Google Pixel 10')).toContainText('Signed Out');
  await expect(dialog(page)).toBeHidden();
  await atRest(page);
  await page.getByRole('button', { name: 'Close This Message' }).click();
  await expect(message(page)).toBeHidden();
  await atRest(page);
});

test.describe('with less movement', () => {
  test.use({ contextOptions: { reducedMotion: 'reduce' } });

  test('pages, sections and dialogs fade, and nothing travels', async ({ page }) => {
    await open(page);
    const turned = await plan(page, nav('activity'));
    expect(of(turned, 'view', 'opacity')).toMatchObject({ from: { opacity: '0' }, duration: 120 });
    await atRest(page);
    const period = await plan(page, '#activity-days-90');
    expect(of(period, 'part:period', 'opacity')!.duration).toBe(120);
    await atRest(page);
    await goTo(page, 'Accounts');
    await atRest(page);
    const rising = await plan(page, '#new-account');
    for (const one of [...turned, ...period, ...rising]) expect(one.changes, one.of).not.toContain('transform');
    expect(rising.some((one) => one.of === 'DIALOG')).toBe(true);
    await page.keyboard.press('Escape');
    await expect(dialog(page)).toBeHidden();
    await expect(page.locator('#leaving')).toHaveCount(0);
  });
});

test.describe('on a phone', () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true });

  test('a dialog comes from the lower edge, and follows the finger down and out, or back', async ({ page }) => {
    await open(page, '#/accounts');
    const rising = await plan(page, '#new-account');
    expect(rising.find((one) => one.of === 'DIALOG' && one.changes.includes('transform'))!.from.transform).toBe('translateY(60%)');
    await atRest(page);
    const sheet = dialog(page);
    const top = async () => Math.round((await sheet.boundingBox())!.y);
    const stood = await top();
    expect((await sheet.boundingBox())!.width).toBe(390);
    expect(stood + Math.round((await sheet.boundingBox())!.height)).toBe(844);
    const title = (await sheet.getByRole('heading', { name: 'New Account' }).boundingBox())!;
    const finger = await page.context().newCDPSession(page);
    const touch = (type: 'touchStart' | 'touchMove' | 'touchEnd', y = 0) => finger.send('Input.dispatchTouchEvent', { type, touchPoints: type === 'touchEnd' ? [] : [{ x: title.x + 40, y }] });
    const pull = async (far: number) => {
      const from = title.y + title.height / 2;
      await touch('touchStart', from);
      for (let i = 1; i <= 8; i++) {
        await touch('touchMove', from + (far * i) / 8);
        await page.waitForTimeout(30);
      }
    };
    // A little way: it goes along, and comes back when it is let go.
    await pull(60);
    expect(await top()).toBe(stood + 60);
    await touch('touchEnd');
    await atRest(page);
    expect(await top()).toBe(stood);
    await expect(sheet).toBeVisible();
    // Further: it is closed, and the focus is back on what opened it.
    await pull(420);
    await touch('touchEnd');
    await expect(sheet).toBeHidden();
    await atRest(page);
  });
});
