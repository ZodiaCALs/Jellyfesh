// Sign-in sheets (ADR-0036; docs/ui.md, "Sign-in sheets"), against the mock servers:
// * Jellyfin's Quick Connect with a QR code of the server's Quick Connect page beside the code,
//   for the mock server known by a name (this browser maps jellyfin.test to 127.0.0.1), and none
//   for 127.0.0.1, which no phone could open;
// * Enter API Key on a Subsonic server that lists OpenSubsonic's apiKeyAuthentication: a key
//   signs in, a wrong one is told in words with the server's help address.

import { type Browser, chromium, expect, type Locator, type Page, test } from '@playwright/test';
import { JELLYFIN, openApp, openSignIn, USER } from './helpers';

test.describe.configure({ mode: 'serial' });

/** The mock Jellyfin server under a name, as the person's devices know a server on their network. */
const NAMED = 'http://jellyfin.test:4620';
const KEYS = 'http://127.0.0.1:4670';

let browser: Browser;
let page: Page;

test.beforeAll(async () => {
  browser = await chromium.launch({
    args: ['--autoplay-policy=no-user-gesture-required', '--host-resolver-rules=MAP jellyfin.test 127.0.0.1'],
    executablePath: process.env.JF_CHROMIUM || undefined,
  });
  page = await browser.newPage({ viewport: { width: 1280, height: 800 } });
  await openApp(page);
});

test.afterAll(async () => {
  await browser.close();
});

/** Starts Quick Connect with Jellyfin at `server` and waits for the code; returns the sheet and its digits. */
async function quickConnect(server: string) {
  const sheet = await openSignIn(page, 'Jellyfin');
  // A server address set before opens the sheet at its sign-in methods, with Change.
  const address = sheet.getByLabel('Server Address');
  const change = sheet.getByRole('button', { name: 'Change' });
  await expect(address.or(change)).toBeVisible();
  if (await change.isVisible()) await change.click();
  await address.fill(server);
  await sheet.getByRole('button', { name: 'Continue' }).click();
  await sheet.getByRole('button', { name: 'Sign In with QR Code' }).click();
  const code = sheet.locator('.code');
  await expect(code).toHaveText(/^\d{3} ?\d{3}$/);
  return { sheet, digits: (await code.textContent())!.replace(/\s/g, '') };
}

async function approve(sheet: Locator, digits: string) {
  const approved = await page.request.post(`${JELLYFIN}/__mock/approve`, { data: { Code: digits } });
  expect(approved.status()).toBe(204);
  await expect(sheet.getByText(`Signed in as ${USER}.`)).toBeVisible({ timeout: 30_000 });
  await sheet.getByRole('button', { name: 'Done' }).click();
}

test('Quick Connect at an address only this device can open has no QR code', async () => {
  const { sheet, digits } = await quickConnect(JELLYFIN);
  await expect(sheet.getByText('Waiting for approval…')).toBeVisible();
  await expect(sheet.getByRole('img', { name: 'Sign-in QR code' })).toHaveCount(0);
  await expect(sheet.getByText('Scan with your phone, sign in to Jellyfin there, then approve.')).toHaveCount(0);
  expect(digits).toMatch(/^\d{6}$/);
  // Closing the sheet ends the flow; the next test signs in.
  await page.keyboard.press('Escape');
  await expect(sheet).toBeHidden();
});

test('Quick Connect shows a QR code of the server’s Quick Connect page beside the code', async () => {
  const { sheet, digits } = await quickConnect(NAMED);
  const qr = sheet.getByRole('img', { name: 'Sign-in QR code' });
  await expect(qr).toBeVisible();
  await expect(qr).toHaveAttribute('data-page', `${NAMED}/web/#/quickconnect?code=${digits}`);
  await expect(sheet.getByText('Scan with your phone, sign in to Jellyfin there, then approve.')).toBeVisible();
  await expect(sheet.getByText('Your phone must reach Jellyfin at the same address as this device.')).toBeVisible();
  await expect(sheet.getByText('Waiting for approval…')).toBeVisible();
  await sheet.screenshot({ path: test.info().outputPath('quick-connect-qr.png') });
  await approve(sheet, digits);
});

test('Enter API Key signs in to a server with OpenSubsonic API keys, and says why a key is refused', async () => {
  const sheet = await openSignIn(page, 'Subsonic');
  await sheet.getByLabel('Server Address').fill(KEYS);
  await sheet.getByRole('button', { name: 'Continue' }).click();
  await sheet.getByRole('button', { name: 'Enter API Key' }).click();
  await sheet.getByLabel('API Key').fill('jf-web-test-key-typo');
  await sheet.getByRole('button', { name: 'Sign In', exact: true }).click();
  const refused = sheet.getByRole('alert');
  await expect(refused).toContainText('The server did not accept this API key.');
  await expect(refused).toContainText('More: https://music.example/settings/players');
  await sheet.getByRole('button', { name: 'Try Again' }).click();
  await sheet.getByLabel('API Key').fill('jf-web-test-key-0001');
  await sheet.getByRole('button', { name: 'Sign In', exact: true }).click();
  await expect(sheet.getByText(`Signed in as ${USER}.`)).toBeVisible();
  await sheet.getByRole('button', { name: 'Done' }).click();
});
