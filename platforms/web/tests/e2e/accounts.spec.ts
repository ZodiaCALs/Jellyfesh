// Jellyfesh Pro accounts in the page (ADR-0057; docs/accounts.md; docs/ui.md, "Accounts"): signing in with a name and a
// password, what is said when it fails, the devices when an account has as many as it allows, making an account with and
// without a code, Your Account with its devices, another password and the account's end, and what Settings says of all of
// it. The owner's list (tests/mock/procodes.mjs) names a Pro server, which is played here (tests/mock/proaccounts.mjs).
//
// With JF_SHOTS=<folder>, it keeps pictures of the sheets there.

import { join } from 'node:path';
import { expect, type Page, test } from '@playwright/test';
import { phone, ProAccounts } from '../mock/proaccounts.mjs';
import { PRO_SERVER, TEST_CODE } from '../mock/procodes.mjs';
import { nav, openApp, settled } from './helpers';
import { audit } from './shapes';

const LIST = 'http://127.0.0.1:4650';
const SHOTS = process.env.JF_SHOTS;
const PASSWORD = 'correct horse battery staple';
const DAY = 86_400_000;

async function setList(change: object) {
  const response = await fetch(`${LIST}/__mock/pro-codes`, { method: 'POST', body: JSON.stringify(change) });
  expect(response.status).toBe(204);
}

test.beforeEach(() => setList({ codes: [TEST_CODE], check_at_launch: true, status: 200, server: PRO_SERVER }));
test.afterAll(() => setList({ codes: [TEST_CODE], check_at_launch: true, status: 200, server: null }));

/** The server plays at its address for this page; then the app, at Settings › Extensions. */
async function open(page: Page, server: ProAccounts) {
  await page.route(`${PRO_SERVER.url}/**`, async (route) => {
    const request = route.request();
    const { status, body } = await server.answer(request.method(), new URL(request.url()).pathname, request.postData());
    await route.fulfill({ status, headers: { 'access-control-allow-origin': '*', 'content-type': 'application/json' }, body });
  });
  await openApp(page);
  await openPro(page);
}

async function openPro(page: Page) {
  await nav(page, 'Settings').click();
  await page.getByRole('tab', { name: 'Extensions' }).click();
  await expect(group(page)).toBeVisible();
}

const group = (page: Page) => page.getByRole('region', { name: 'Jellyfesh Pro' });
const signIn = (page: Page) => page.getByRole('dialog', { name: 'Sign In to Jellyfesh Pro' });
const making = (page: Page) => page.getByRole('dialog', { name: 'Make an Account' });
const yours = (page: Page) => page.getByRole('dialog', { name: 'Your Account' });
const button = (page: Page, name: string) => group(page).getByRole('button', { name, exact: true });

/** Every control in the sheet as its kind should be; with JF_SHOTS, pictures of it. */
async function shoot(page: Page, name: string) {
  await settled(page);
  expect((await audit(page)).problems, name).toEqual([]);
  if (!SHOTS) return;
  const change = (part: object) => page.evaluate((part) => (globalThis as any).jellyfesh.settings.update((d: any) => Object.assign(d, part)), part);
  for (const appearance of ['light', 'dark']) {
    await change({ appearance });
    await page.waitForTimeout(450);
    await page.screenshot({ path: join(SHOTS, `accounts-${name}-${appearance}.png`) });
  }
  await change({ appearance: 'light' });
}

async function fill(page: Page, sheet: ReturnType<typeof signIn>, name: string, password: string) {
  await sheet.getByLabel('Account Name').fill(name);
  await sheet.getByLabel('Password', { exact: true }).fill(password);
}

test('an account signs in with its name and password, and Settings says who and how its Pro stands', async ({ page }) => {
  const server = new ProAccounts();
  const taro = await server.make('Taro', PASSWORD, { pro: true, until_ms: Date.UTC(2031, 5, 1, 12) });
  await open(page, server);
  // Sign In… is the suggested button, before Enter Code….
  await expect(group(page).getByText('AI Lyrics, AI Sorting and Customize are part of Jellyfesh Pro.')).toBeVisible();
  await expect(button(page, 'Sign In…')).toHaveClass(/primary/);
  await expect(button(page, 'Enter Code…')).toHaveClass(/quiet/);
  expect(server.asked).toEqual([]);

  await button(page, 'Sign In…').click();
  const sheet = signIn(page);
  await expect(sheet.getByLabel('Account Name')).toBeFocused();
  // Opening it asks who makes accounts, and says nothing of the person.
  await expect.poll(() => server.asked).toEqual([{ path: '/v1/status', body: null }]);
  await expect(sheet.getByRole('button', { name: 'Sign In', exact: true })).toBeDisabled();
  await expect(sheet.getByText('Your password stays on this device: only a key made from it is sent.')).toBeVisible();
  await shoot(page, 'sign-in');

  // The password shows while it is asked to.
  const password = sheet.getByLabel('Password', { exact: true });
  await fill(page, sheet, 'taro', 'another password');
  await expect(password).toHaveAttribute('type', 'password');
  await sheet.getByRole('button', { name: 'Show Password' }).click();
  await expect(password).toHaveAttribute('type', 'text');
  await sheet.getByRole('button', { name: 'Hide Password' }).click();

  // Refused: why, never which of the two; what was typed stays, and typing again takes the words away.
  await password.press('Enter');
  await expect(sheet.getByRole('alert')).toHaveText('That name or password isn’t right.');
  await expect(sheet.getByLabel('Account Name')).toHaveValue('taro');
  await expect(password).toHaveValue('another password');
  await expect(password).toBeFocused();
  await shoot(page, 'wrong');
  await password.fill(PASSWORD);
  await expect(sheet.getByRole('alert')).toHaveCount(0);

  // While it runs the button says so and can't be pressed again.
  let go = () => {};
  server.held = new Promise<void>((done) => (go = done));
  await password.press('Enter');
  await expect(sheet.getByRole('button', { name: 'Signing In…' })).toBeDisabled();
  go();
  server.held = null;
  await expect(sheet).toHaveCount(0);
  await expect(page.locator('.toast', { hasText: 'Jellyfesh Pro is on.' })).toBeVisible();
  await expect(group(page).getByText('Signed in as Taro · Pro is on · checked today')).toBeVisible();
  await expect(group(page).getByText('Pro of this account works until Jun 1, 2031.')).toBeVisible();
  for (const gone of ['Sign In…', 'Enter Code…', 'Check Again']) await expect(button(page, gone)).toHaveCount(0);
  await shoot(page, 'on');

  // Nothing that was sent or kept has the password, and the next visit is signed in.
  expect(JSON.stringify(server.asked)).not.toContain('horse');
  expect(await page.evaluate(() => JSON.stringify({ ...localStorage }))).not.toContain('horse');
  await page.goto('./?e2e');
  await openPro(page);
  await expect(group(page).getByText('Signed in as Taro · Pro is on · checked today')).toBeVisible();

  // Signed out from elsewhere: it says so, and offers the same account again.
  server.signOut(taro, taro.devices[0].device);
  await page.goto('./?e2e');
  await openPro(page);
  await expect(group(page).getByText('This device was signed out of Taro, so Pro is off. Sign in again to use it here.')).toBeVisible();
  await expect(button(page, 'Your Account…')).toHaveCount(0);
  await button(page, 'Sign In…').click();
  await expect(signIn(page).getByLabel('Account Name')).toHaveValue('Taro');
  await expect(signIn(page).getByLabel('Password', { exact: true })).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(signIn(page)).toHaveCount(0);
  await button(page, 'Sign Out…').click();
  const question = page.getByRole('dialog', { name: 'Sign Out of “Taro”?' });
  await expect(question).toContainText('Pro features stop on this device until you sign in again. Your music stays.');
  await question.getByRole('button', { name: 'Sign Out', exact: true }).click();
  await expect(group(page).getByText('AI Lyrics, AI Sorting and Customize are part of Jellyfesh Pro.')).toBeVisible();
});

test('with as many devices as the account allows, one is chosen to go for this one', async ({ page }) => {
  const server = new ProAccounts();
  const old = phone({ device: 'ab'.repeat(16), platform: 'macos', model: 'Mac14,2', os: 'macOS 15.2', app: '0.1.2', last_ms: Date.now() - 40 * DAY });
  const taro = await server.make('Taro', PASSWORD, { pro: true, limit: 2, devices: [phone(), old] });
  await open(page, server);
  await button(page, 'Sign In…').click();
  const sheet = signIn(page);
  await fill(page, sheet, 'Taro', PASSWORD);
  await sheet.getByRole('button', { name: 'Sign In', exact: true }).click();
  await expect(sheet.getByText('This account is signed in on as many devices as it allows (2). Choose one to sign out:')).toBeVisible();
  const devices = sheet.getByRole('list', { name: 'Devices' }).getByRole('listitem');
  await expect(devices).toHaveCount(2);
  await expect(devices.nth(0)).toContainText('Pixel 9 · Android 15');
  await expect(devices.nth(0)).toContainText('Jellyfesh 0.2.0 · last used yesterday');
  await expect(devices.nth(1)).toContainText('Jellyfesh 0.1.2 · last used last month');
  await shoot(page, 'limit');
  // Back keeps what was typed.
  await sheet.getByRole('button', { name: 'Back' }).click();
  await expect(sheet.getByLabel('Password', { exact: true })).toHaveValue(PASSWORD);
  await sheet.getByRole('button', { name: 'Sign In', exact: true }).click();
  await devices.nth(1).getByRole('button', { name: 'Sign Out and Sign In Here' }).click();
  await expect(sheet).toHaveCount(0);
  await expect(group(page).getByText('Signed in as Taro · Pro is on · checked today')).toBeVisible();
  expect(taro.devices.map((device: { model: string }) => device.model)).toEqual(['Pixel 9', expect.stringContaining('Chrom')]);
});

test('an account is made, with a code, without one, and not where only the seller makes them', async ({ page }) => {
  const server = new ProAccounts();
  await server.make('Taro', PASSWORD);
  await open(page, server);
  await button(page, 'Sign In…').click();
  await signIn(page).getByRole('button', { name: 'Make an Account…' }).click();
  const sheet = making(page);
  await settled(page);
  await expect(sheet.getByLabel('Account Name')).toBeFocused();
  await expect(sheet.getByText('3 to 64 letters, numbers and . _ - @ +, without spaces.')).toBeVisible();
  await expect(sheet.getByText('Without a code, Pro turns on when the seller gives it to your account.')).toBeVisible();
  await expect(sheet.getByLabel('Password', { exact: true })).toHaveAttribute('autocomplete', 'new-password');
  await shoot(page, 'make');
  const make = sheet.getByRole('button', { name: 'Make an Account', exact: true });
  for (const [name, password, why, field] of [
    ['two words', PASSWORD, 'This name can’t be used. Use 3 to 64 letters, numbers and . _ - @ +, without spaces.', 'Account Name'],
    ['hanako', 'short', 'Use at least 8 characters for the password.', 'Password'],
    ['TARO', PASSWORD, 'This name is taken. Choose another, or sign in if it is yours.', 'Account Name'],
  ]) {
    await fill(page, sheet, name, password);
    await make.click();
    await expect(sheet.getByRole('alert')).toHaveText(why);
    await expect(sheet.getByLabel(field, { exact: true })).toBeFocused();
  }
  await fill(page, sheet, 'hanako', PASSWORD);
  await make.click();
  await expect(sheet).toHaveCount(0);
  const line = 'Signed in as hanako. This account has no Pro yet.';
  await expect(page.locator('.toast', { hasText: line })).toBeVisible();
  await expect(group(page).locator('.status')).toHaveText(line);

  // The seller gives it Pro meanwhile: Check Again.
  server.accounts.find((account) => account.name === 'hanako').pro = true;
  await button(page, 'Check Again').click();
  await expect(group(page).locator('.status')).toHaveText('Signed in as hanako · Pro is on · checked today');

  // Where the server asks for a code it must be there, and belongs to the account from then on.
  await button(page, 'Sign Out…').click();
  await page.getByRole('dialog', { name: 'Sign Out of “hanako”?' }).getByRole('button', { name: 'Sign Out', exact: true }).click();
  server.signUp = 'code';
  await button(page, 'Sign In…').click();
  await signIn(page).getByRole('button', { name: 'Make an Account…' }).click();
  await settled(page);
  await expect(sheet.getByText('Your Jellyfesh Pro code belongs to the account from then on. Its devices go on as before.')).toBeVisible();
  await fill(page, sheet, 'jiro', PASSWORD);
  await expect(make).toBeDisabled();
  await sheet.getByLabel('Code', { exact: true }).fill(TEST_CODE);
  await make.click();
  await expect(sheet).toHaveCount(0);
  await expect(group(page).locator('.status')).toHaveText('Signed in as jiro · Pro is on · checked today');
  expect(JSON.stringify(server.asked)).not.toContain('TESTC');

  // Only the seller makes them: there is no such button.
  await button(page, 'Sign Out…').click();
  await page.getByRole('dialog', { name: 'Sign Out of “jiro”?' }).getByRole('button', { name: 'Sign Out', exact: true }).click();
  server.signUp = 'closed';
  await button(page, 'Sign In…').click();
  await expect(signIn(page).getByRole('button', { name: 'Make an Account…' })).toHaveCount(0);
  await signIn(page).getByRole('button', { name: 'Enter Code Instead…' }).click();
  await expect(page.getByRole('dialog', { name: 'Enter Code' })).toBeVisible();
});

test('Your Account has its devices, another password, and its end', async ({ page }) => {
  const server = new ProAccounts();
  const taro = await server.make('Taro', PASSWORD, { pro: true, temporary: true, devices: [phone(), phone({ device: 'cd'.repeat(16), platform: 'windows', model: 'Surface Laptop', os: 'Windows 11' })] });
  await open(page, server);
  await button(page, 'Sign In…').click();
  await fill(page, signIn(page), 'Taro', PASSWORD);
  await page.keyboard.press('Enter');
  await expect(signIn(page)).toHaveCount(0);

  // The seller made its password: Settings asks for another, and leads there.
  await expect(group(page).getByText('Your password was made for you. Choose your own.')).toBeVisible();
  await button(page, 'Change Password…').click();
  const sheet = yours(page);
  await expect(sheet.getByLabel('Current Password')).toBeFocused();
  const devices = sheet.getByRole('list', { name: 'Devices' }).getByRole('listitem');
  await expect(sheet.getByRole('heading', { name: 'Devices (3 of 3)' })).toBeVisible();
  await expect(devices.nth(0)).toContainText('This Device');
  await expect(devices.nth(0).getByRole('button')).toHaveCount(0);
  await shoot(page, 'yours');
  const own = 'another long password';
  for (const [current, next, why, field] of [
    ['not this one', own, 'That name or password isn’t right.', 'Current Password'],
    [PASSWORD, 'short', 'Use at least 8 characters for the password.', 'New Password'],
  ]) {
    await sheet.getByLabel('Current Password').fill(current);
    await sheet.getByLabel('New Password').fill(next);
    await sheet.getByRole('button', { name: 'Change Password', exact: true }).click();
    await expect(sheet.getByRole('alert')).toHaveText(why);
    await expect(sheet.getByLabel(field)).toBeFocused();
  }
  await sheet.getByLabel('New Password').fill(own);
  await page.keyboard.press('Enter');
  await expect(sheet.getByText('Your password is changed.')).toBeVisible();
  await expect(sheet.getByText('Your password was made for you. Choose your own.')).toHaveCount(0);
  await expect(sheet.getByRole('button', { name: 'Change Password…' })).toBeFocused();

  // One device, then all others.
  await devices.filter({ hasText: 'Surface Laptop' }).getByRole('button', { name: 'Sign Out', exact: true }).click();
  await expect(devices).toHaveCount(2);
  await sheet.getByRole('button', { name: 'Sign Out All Others' }).click();
  await expect(devices).toHaveCount(1);
  await expect(sheet.getByRole('button', { name: 'Sign Out All Others' })).toHaveCount(0);
  expect(taro.devices).toHaveLength(1);

  // Its end asks with the password.
  await sheet.getByRole('button', { name: 'Delete Account…' }).click();
  const end = page.getByRole('dialog', { name: 'Delete the Account “Taro”?' });
  await expect(end).toContainText('This can’t be undone.');
  await shoot(page, 'delete');
  await end.getByLabel('Password', { exact: true }).fill(PASSWORD);
  await page.keyboard.press('Enter');
  await expect(end.getByRole('alert')).toHaveText('That name or password isn’t right.');
  // Esc closes only the question.
  await page.keyboard.press('Escape');
  await expect(end).toHaveCount(0);
  await expect(sheet).toBeVisible();
  await sheet.getByRole('button', { name: 'Delete Account…' }).click();
  await end.getByLabel('Password', { exact: true }).fill(own);
  await end.getByRole('button', { name: 'Delete Account', exact: true }).click();
  await expect(sheet).toHaveCount(0);
  await expect(group(page).getByText('AI Lyrics, AI Sorting and Customize are part of Jellyfesh Pro.')).toBeVisible();
  expect(server.accounts).toEqual([]);
});

test('a code beside an account, and a server that does not answer, say what is so', async ({ page }) => {
  const server = new ProAccounts();
  await server.make('Taro', PASSWORD);
  await open(page, server);
  await button(page, 'Sign In…').click();
  const sheet = signIn(page);
  await fill(page, sheet, 'Taro', PASSWORD);
  for (const [refuses, why] of [
    ['wait', 'Too many tries. Try again in 15 minutes.'],
    ['blocked', 'This account can’t sign in now. Ask the seller.'],
  ]) {
    server.refuses = refuses;
    await sheet.getByRole('button', { name: 'Sign In', exact: true }).click();
    await expect(sheet.getByRole('alert')).toHaveText(why);
  }
  server.away = true;
  await sheet.getByRole('button', { name: 'Sign In', exact: true }).click();
  await expect(sheet.getByRole('alert')).toHaveText('Couldn’t sign in: the Jellyfesh Pro server didn’t answer. Try again later.');
  server.away = false;
  await sheet.getByRole('button', { name: 'Sign In', exact: true }).click();
  await expect(sheet).toHaveCount(0);

  // Without Pro, a code is joined to the account: from Your Account, too.
  await expect(group(page).locator('.status')).toHaveText('Signed in as Taro. This account has no Pro yet.');
  await button(page, 'Your Account…').click();
  await yours(page).getByRole('button', { name: 'Add a Code…' }).click();
  await expect(yours(page)).toHaveCount(0);
  const code = page.getByRole('dialog', { name: 'Enter Code' });
  await code.getByLabel('Code').fill(TEST_CODE);
  await code.getByRole('button', { name: 'Activate' }).click();
  await expect(code).toHaveCount(0);
  await expect(group(page).locator('.status')).toHaveText('Signed in as Taro · Pro is on · checked today');
});

test('the sheets fit a phone, larger text and the other languages', async ({ browser }) => {
  const context = await browser.newContext({ viewport: { width: 390, height: 780 }, hasTouch: true, isMobile: true });
  const page = await context.newPage();
  const server = new ProAccounts();
  await server.make('a-rather-long-account-name@example.com', PASSWORD, { pro: true, limit: 2, devices: [phone(), phone({ device: 'cd'.repeat(16), model: 'A phone whose model has a long name', platform: 'android' })] });
  await open(page, server);
  for (const [language, text] of [
    ['en', 1],
    ['ja', 1.3],
    ['zh-Hans', 1],
    ['zh-Hant', 1.3],
  ] as const) {
    await page.evaluate(
      ({ language, text }) => {
        const app = (globalThis as any).jellyfesh;
        app.settings.update((d: any) => (d.language = language));
        if (text === 1) app.look.resolve();
        else app.look.set(JSON.parse(app.jf.resolve_look(JSON.stringify({ text_scale: text }), 'org.example.large')));
      },
      { language, text },
    );
    await expect(page.locator('html')).toHaveAttribute('lang', language);
    const dialog = page.locator('dialog[open]');
    const fits = async (name: string) => {
      await settled(page);
      const wide = await dialog.evaluate((sheet) => [...sheet.querySelectorAll('.body, form, .devices, li')].filter((part) => part.scrollWidth > part.clientWidth + 1).map((part) => part.className));
      expect(wide, `${name}, ${language}`).toEqual([]);
      await shoot(page, `phone-${name}-${language}`);
    };
    await page.evaluate(() => ((globalThis as any).jellyfesh.pro.accountSheet = true));
    await fits('sign-in');
    await dialog.locator('#account-name').fill('a-rather-long-account-name@example.com');
    await dialog.locator('#account-password').fill(PASSWORD);
    await dialog.locator('button[type=submit]').click();
    await expect(dialog.locator('.devices li')).toHaveCount(2);
    await fits('limit');
    await page.evaluate(() => ((globalThis as any).jellyfesh.pro.accountSheet = false));
    await expect(dialog).toHaveCount(0);
  }
  await context.close();
});
