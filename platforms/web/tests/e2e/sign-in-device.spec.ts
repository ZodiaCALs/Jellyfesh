// Sign In This Device in Jellyfesh Web (ADR-0054; docs/sign-in-this-device.md): the owner's list names a
// Pro server, and the page asks once whether this browser may sign in with it. The first offer after the
// guides, with nothing sent before the person agrees; Not Now, and the offer in Settings afterwards; a
// code at its device limit; a code entered while the list names a server, which waits for the sign-in; and
// a code that is not kept any more. The list is the mock's (tests/mock/procodes.mjs); the server is played
// here, at an address nothing answers, with answers signed by the test seed.
//
// With JF_SHOTS=<folder>, it keeps pictures of the offer there.

import { join } from 'node:path';
import { expect, type Page, type Request, test } from '@playwright/test';
import { PRO_SERVER, proAnswer, TEST_CODE } from '../mock/procodes.mjs';
import { nav, openApp, settled } from './helpers';
import { audit } from './shapes';

const LIST = 'http://127.0.0.1:4650';
const SHOTS = process.env.JF_SHOTS;
const DAY = 86_400_000;

test.describe.configure({ mode: 'serial' });

let page: Page;
/** What reached the Pro server, and what it answers. */
const asked: Request[] = [];
let answer: { verdict?: string; devices?: number } = {};
/** Until this resolves, the server does not answer. */
let held: Promise<void> | null = null;

async function setList(change: object) {
  const response = await fetch(`${LIST}/__mock/pro-codes`, { method: 'POST', body: JSON.stringify(change) });
  expect(response.status).toBe(204);
}

const dialog = () => page.getByRole('dialog', { name: 'Sign In This Device' });
const change = (part: object) => page.evaluate((part) => (globalThis as any).jellyfesh.settings.update((d: any) => Object.assign(d, part)), part);
const offer = () => page.evaluate(() => (globalThis as any).jellyfesh.pro.snapshot.sign_in);
const medium = (ms: number) => new Intl.DateTimeFormat('en', { dateStyle: 'medium' }).format(new Date(ms));

async function openPro() {
  await nav(page, 'Settings').click();
  await page.getByRole('tab', { name: 'Extensions' }).click();
  await expect(page.getByRole('heading', { name: 'Jellyfesh Pro' })).toBeVisible();
}

async function enterCode() {
  await page.getByRole('button', { name: 'Enter Code…' }).click();
  const sheet = page.getByRole('dialog', { name: 'Enter Code' });
  await sheet.getByLabel('Code').fill(TEST_CODE);
  await sheet.getByRole('button', { name: 'Activate' }).click();
  await expect(sheet).toBeHidden();
}

async function shoot(name: string) {
  expect((await audit(page)).problems, name).toEqual([]);
  if (!SHOTS) return;
  for (const appearance of ['light', 'dark']) {
    await change({ appearance });
    await page.waitForTimeout(450);
    await page.screenshot({ path: join(SHOTS, `sign-in-device-${name}-${appearance}.png`) });
  }
  await change({ appearance: 'light' });
}

test.beforeAll(async ({ browser }) => {
  await setList({ codes: [TEST_CODE], check_at_launch: true, status: 200, server: null });
  page = await browser.newPage({ viewport: { width: 1280, height: 800 }, locale: 'en' });
  await page.route(`${PRO_SERVER.url}/**`, async (route) => {
    asked.push(route.request());
    await held;
    await route.fulfill({
      status: 200,
      headers: { 'access-control-allow-origin': '*', 'content-type': 'application/json' },
      body: await proAnswer(route.request().postData()!, answer),
    });
  });
  await openApp(page);
});

test.afterAll(async () => {
  await setList({ codes: [TEST_CODE], check_at_launch: true, status: 200, server: null });
  await page.close();
});

test('the first offer comes by itself after the guides, once, and nothing is sent before the person agrees', async () => {
  await openPro();
  await enterCode();
  await expect(page.getByText('Jellyfesh Pro is on.')).toBeVisible();
  expect(await offer()).toBeNull();

  // The owner names a server. At the next visit the guides are first, then the offer.
  await setList({ server: PRO_SERVER });
  await page.goto('./?e2e&welcome&plugins');
  const welcome = page.getByRole('dialog', { name: 'Welcome to Jellyfesh' });
  const guide = page.getByRole('dialog', { name: 'Managing Plugins' });
  await expect(welcome).toBeVisible();
  await expect.poll(async () => (await offer())?.prompt).toBe(true);
  await expect(dialog()).toHaveCount(0);
  await welcome.getByRole('button', { name: 'Continue' }).click();
  await expect(guide).toBeVisible();
  await expect(dialog()).toHaveCount(0);
  await guide.getByRole('button', { name: 'Skip' }).click();
  await expect(dialog()).toBeVisible();
  await expect(guide).toHaveCount(0);
  const { until_ms } = await offer();
  expect(Math.abs(until_ms - Date.now() - 14 * DAY)).toBeLessThan(DAY);
  await expect(dialog()).toContainText('Your Jellyfesh Pro code now signs in the devices it is used on');
  await expect(dialog()).toContainText('It never gets the code itself or anything about your music.');
  await expect(dialog()).toContainText(`Jellyfesh Pro stays on until ${medium(until_ms)} without it, then pauses until you sign in.`);
  await shoot('first');
  expect(asked).toHaveLength(0);

  // Not Now: Pro stays on, and the offer does not come by itself again.
  await dialog().getByRole('button', { name: 'Not Now' }).click();
  await expect(dialog()).toHaveCount(0);
  expect(await page.evaluate(() => (globalThis as any).jellyfesh.pro.active)).toBe(true);
  await page.goto('./?e2e');
  await expect(page.getByRole('heading', { name: 'Home', level: 1 })).toBeVisible();
  await expect.poll(offer).toMatchObject({ prompt: false, needed: false, until_ms });
  await page.waitForTimeout(300);
  await expect(page.locator('dialog[open]')).toHaveCount(0);
  expect(asked).toHaveLength(0);
});

test('Settings offers it again: a full code says why, and then this device is signed in', async () => {
  await openPro();
  const { until_ms } = await offer();
  await expect(page.getByText('Pro is on · code …-JFWEB · checked today')).toBeVisible();
  await expect(page.getByText(`Sign in this device by ${medium(until_ms)} to keep Pro on.`)).toBeVisible();
  // A server is known now, so Settings says what entering a code sends.
  await expect(page.getByText(/^Entering a code signs this device in with the Jellyfesh Pro server/)).toBeVisible();
  await shoot('settings');
  const again = page.getByRole('button', { name: 'Sign In This Device…' });
  await again.click();
  const signIn = dialog().getByRole('button', { name: 'Sign In This Device' });

  // It says that it runs; Not Now stays.
  let release = () => {};
  held = new Promise((resolve) => (release = resolve));
  answer = { verdict: 'limit', devices: 3 };
  await signIn.click();
  await expect(dialog().getByRole('button', { name: 'Signing In…' })).toBeDisabled();
  await expect(dialog().getByRole('button', { name: 'Not Now' })).toBeEnabled();
  release();
  held = null;
  const alert = dialog().getByRole('alert');
  await expect(alert).toHaveText('This code has reached its device limit (3). Remove it from one of its devices, or ask the seller to sign one out.');
  await expect(signIn).toBeFocused();
  expect((await alert.boundingBox())!.y).toBeLessThan((await signIn.boundingBox())!.y);
  await shoot('error');

  answer = { verdict: 'active' };
  await signIn.click();
  await expect(dialog()).toHaveCount(0);
  await expect(page.getByText('Pro is on · code …-JFWEB · signed in on this device · checked today')).toBeVisible();
  await expect(again).toHaveCount(0);
  expect(await offer()).toBeNull();
  for (const request of asked) {
    expect([request.method(), request.url()]).toEqual(['POST', `${PRO_SERVER.url}/v1/activate`]);
    expect(request.postData()!.toUpperCase()).not.toContain('TESTC');
    expect(JSON.stringify(await request.allHeaders()).toUpperCase()).not.toContain('TESTC');
  }
});

test('a code entered while the list names a server waits for the sign-in, and says so everywhere', async () => {
  await page.getByRole('button', { name: 'Remove Code…' }).click();
  await page.getByRole('dialog', { name: 'Remove the Code?' }).getByRole('button', { name: 'Remove Code' }).click();
  await expect(page.getByText('AI Lyrics, AI Sorting and Customize are part of Jellyfesh Pro.')).toBeVisible();
  // As a browser that never read the list: it doesn't know the server yet, and Enter Code says what is sent.
  await page.evaluate(() => localStorage.removeItem('jellyfesh.pro-code'));
  await page.reload();
  await openPro();
  await page.getByRole('button', { name: 'Enter Code…' }).click();
  await expect(page.getByRole('dialog', { name: 'Enter Code' })).toContainText('If the code signs devices in, Jellyfesh asks you first.');
  if (SHOTS) await shoot('enter-code');
  await page.keyboard.press('Escape');
  const before = asked.length;
  await enterCode();
  // Kept, but Pro is not on: the offer follows at once.
  await expect(dialog()).toContainText('Jellyfesh Pro is paused until you sign in. Your music and everything else go on as before.');
  await expect(page.getByText('Jellyfesh Pro is on.')).toHaveCount(0);
  expect(asked).toHaveLength(before);
  await page.keyboard.press('Escape');
  await expect(dialog()).toHaveCount(0);
  await expect.poll(offer).toMatchObject({ prompt: false, needed: true });
  const line = 'Pro is paused: sign in this device to use your code.';
  await expect(page.getByText(line)).toBeVisible();
  await expect(page.getByText(/^Sign in this device by/)).toHaveCount(0);
  await shoot('needed-settings');

  // The Pro sheet, from a Pro feature: the same line and the same button, before Enter Code….
  await page.evaluate(() => (globalThis as any).jellyfesh.pro.require(() => {}));
  const pro = page.getByRole('dialog', { name: 'Jellyfesh Pro' });
  await expect(pro).toContainText(line);
  const [signIn, code] = [pro.getByRole('button', { name: 'Sign In This Device…' }), pro.getByRole('button', { name: 'Enter Code…' })];
  await settled(page);
  expect((await signIn.boundingBox())!.y).toBeLessThan((await code.boundingBox())!.y);
  await shoot('needed-pro');
  await signIn.click();
  await expect(pro).toHaveCount(0);
  await dialog().getByRole('button', { name: 'Sign In This Device' }).click();
  await expect(dialog()).toHaveCount(0);
  expect(await page.evaluate(() => (globalThis as any).jellyfesh.pro.active)).toBe(true);
});

test('a code that is not kept any more is entered again', async () => {
  await page.getByRole('button', { name: 'Remove Code…' }).click();
  await page.getByRole('dialog', { name: 'Remove the Code?' }).getByRole('button', { name: 'Remove Code' }).click();
  await page.evaluate(() => localStorage.removeItem('jellyfesh.pro-code'));
  await page.reload();
  await openPro();
  await enterCode();
  await expect(dialog()).toBeVisible();
  await page.evaluate(() => (globalThis as any).jellyfesh.pro.store.setSecret('~pro', 'code', null));
  await dialog().getByRole('button', { name: 'Sign In This Device' }).click();
  const code = page.getByRole('dialog', { name: 'Enter Code' });
  await expect(code).toBeVisible();
  await expect(dialog()).toHaveCount(0);
  // Closed without a code, nothing comes by itself; Settings opens Enter Code again.
  await page.keyboard.press('Escape');
  await expect(code).toHaveCount(0);
  await page.waitForTimeout(300);
  await expect(page.locator('dialog[open]')).toHaveCount(0);
  await page.getByRole('button', { name: 'Sign In This Device…' }).click();
  await code.getByLabel('Code').fill(TEST_CODE);
  await code.getByRole('button', { name: 'Activate' }).click();
  await expect(code).toHaveCount(0);
  await expect(page.getByText('Jellyfesh Pro is on.')).toBeVisible();
  await expect(page.getByText('Pro is on · code …-JFWEB · signed in on this device · checked today')).toBeVisible();
});

test('on a phone and in every language nothing is cut, with larger text too', async () => {
  const show = (part: object) =>
    page.evaluate((part) => {
      const { pro } = (globalThis as any).jellyfesh;
      pro.snapshot = {
        ...pro.snapshot,
        sign_in: { until_ms: Date.now() + 14 * 86_400_000, needed: false, prompt: false, signing_in: false, error: null, devices_in_use: null, code_needed: false, ...part },
      };
      pro.signInSheet = true;
    }, part);
  const sheet = page.locator('dialog[open]');
  try {
    for (const [width, height] of [[390, 844], [320, 568], [834, 1112]]) {
      await page.setViewportSize({ width, height });
      for (const [language, text] of [['en', 1], ['ja', 1], ['ja', 1.3], ['zh-Hans', 1], ['zh-Hant', 1]] as const) {
        await change({ language });
        await page.evaluate((text) => {
          const app = (globalThis as any).jellyfesh;
          if (text === 1) app.look.resolve();
          else app.look.set(JSON.parse(app.jf.resolve_look(JSON.stringify({ text_scale: text }), 'org.example.large')));
        }, text);
        await show(language === 'en' ? { error: 'Offline' } : {});
        await expect(sheet).toBeVisible();
        const where = `${width} px, ${language}, ${text}`;
        expect((await audit(page)).problems, where).toEqual([]);
        const buttons = sheet.locator('.sheet-actions');
        await buttons.scrollIntoViewIfNeeded();
        const measured = await sheet.evaluate((element) => ({
          sideways: element.querySelector('.body')!.scrollWidth - element.querySelector('.body')!.clientWidth,
          itself: element.scrollHeight - element.clientHeight,
          inside: [...element.querySelectorAll('.sheet-actions button')].every((button) => {
            const [box, frame] = [button.getBoundingClientRect(), element.getBoundingClientRect()];
            return box.left >= frame.left && box.right <= frame.right && box.bottom <= frame.bottom;
          }),
        }));
        expect(measured, where).toEqual({ sideways: 0, itself: 0, inside: true });
        if (SHOTS) {
          await page.waitForTimeout(350);
          await page.screenshot({ path: join(SHOTS, `sign-in-device-${width}-${language}${text > 1 ? '-large' : ''}.png`) });
        }
        await page.evaluate(() => ((globalThis as any).jellyfesh.pro.signInSheet = false));
        await expect(sheet).toHaveCount(0);
      }
    }
  } finally {
    await change({ language: 'en' });
  }
});
