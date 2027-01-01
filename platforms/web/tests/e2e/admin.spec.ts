// The owner's control panel for Pro codes (website/admin, ADR-0032 §4, ADR-0043, ADR-0054), served as
// GitHub Pages serves the site (tests/mock/site.mjs), against stand-ins for GitHub and the Pro server
// (admin-fakes.ts): sign in with a token and the TEST signing key ([7; 32], key id 3, never a release
// key), make the branch with the first code, add codes with a limit and an expiry, check, remove,
// restore and delete them, turn the switch; a code's page with its sessions and history, Sign Out,
// changing its expiry, limit and note, and showing it again; codes made without a lock; all sessions
// with their filters; what the Overview and Activity count; setting the server up from its first step
// to its last, with and without the permissions to do it here; each failure in the owner's words; the
// token kept in memory only, or remembered sealed with the signing key, and forgotten when it doesn't
// open. Every list it publishes is checked with the panel's own code, as the apps check it, and every
// request to the Pro server with the owner's public key.

import { expect, type Locator, type Page, test } from '@playwright/test';
import * as codes from '../../../../website/admin/codes.js';
import {
  ADMIN,
  API,
  blockEverything,
  deployed,
  DEPLOYED,
  deploying,
  device,
  entry,
  failed,
  fakeGitHub,
  fakeServer,
  happened,
  leftOut,
  newRun,
  published,
  publishList,
  SAMPLE,
  sample,
  sampleAccounts,
  SERVER,
  SERVER_KEY,
  signIn,
  TEST_SECRET,
} from './admin-fakes';
import { atRest, DAY, dialog, everythingIsNamed, goTo, heading, message, newCode, row, sayYes } from './admin-page';

/** Everything this origin keeps in the tab's storage, as text. */
function storedText(page: Page): Promise<string> {
  return page.evaluate(() => JSON.stringify({ ...sessionStorage }) + JSON.stringify({ ...localStorage }));
}

test.beforeEach(async ({ page }) => {
  await blockEverything(page);
});

test('the panel is hidden from search engines and says what it needs', async ({ page }) => {
  await page.goto(ADMIN);
  await expect(page).toHaveTitle('Control Panel · Jellyfesh Pro');
  await expect(page.locator('meta[name="robots"]')).toHaveAttribute('content', 'noindex, nofollow');
  await expect(page.getByLabel('Repository')).toHaveValue('owner/jellyfesh');
  await expect(page.getByText('Contents: Read and write on this repository only')).toBeVisible();
  // GitHub's form for the token, filled in for this repository.
  const link = new URL((await page.getByRole('link', { name: 'Make One on GitHub' }).getAttribute('href'))!);
  expect(Object.fromEntries(link.searchParams)).toMatchObject({ target_name: 'owner', contents: 'write' });
});

test('the first code makes the branch, and codes are added, checked and removed', async ({ page }) => {
  await blockEverything(page, { server: SERVER });
  const fake = await fakeGitHub(page);
  await fakeServer(page);
  await page.goto(ADMIN);
  await signIn(page);
  await expect(heading(page, 'Overview')).toBeVisible();
  await expect(page).toHaveTitle('Overview · Control Panel · Jellyfesh Pro');
  await expect(page.getByText('No list yet: adding the first code makes it.')).toBeVisible();
  await goTo(page, 'Settings');
  await expect(page.getByRole('switch', { name: 'Check Codes at Every Launch' })).toBeChecked();
  await goTo(page, 'Codes');
  await expect(page.getByRole('heading', { name: 'No Codes Yet' })).toBeVisible();

  // The first code, with a note only the owner can read.
  await page.getByRole('button', { name: 'New Code' }).first().click();
  await dialog(page).getByLabel('Note').fill('Kim, Kickstarter backer');
  await dialog(page).getByRole('button', { name: 'Add Code' }).click();
  const shown = page.locator('#new-code-text');
  await expect(shown).toHaveText(/^[0-9A-HJKMNP-TV-Z]{5}(-[0-9A-HJKMNP-TV-Z]{5}){3}$/);
  const first = (await shown.textContent())!;
  await expect(page.getByText('Copy it and give it to its holder. Its page can show it again.')).toBeVisible();
  await expect(page.getByText('Apps accept it within about 5 minutes.')).toBeVisible();
  await dialog(page).getByRole('button', { name: 'Done' }).click();
  // A branch of its own: a commit with no parent, then the ref.
  expect(fake.branchCommits).toEqual([{ message: 'Pro codes: one added', parents: [] }]);
  expect(fake.calls.map((c) => `${c.method} ${c.path.split('?')[0].replace(API, '')}`)).toContain('POST /repos/owner/jellyfesh/git/refs');
  let list = await published(fake);
  expect(list.version).toBe(1);
  expect(list.format).toBe(2);
  expect(list.check_at_launch).toBe(true);
  expect(list.codes.map((c: { hash: string }) => c.hash)).toEqual([await codes.hashCode(codes.normalise(first)!)]);
  // Format 2: the lock of its proof, the default limit, and the code kept sealed for its page.
  const made = list.codes[0] as any;
  expect(made.lock).toBe(await codes.lockOf(codes.normalise(first)!));
  expect(made.devices).toBe(3);
  expect(made.expires_ms).toBeUndefined();
  const key = await codes.signingKey(TEST_SECRET, 3);
  expect(await codes.openCode(key.codeKey, made.hash, made.code)).toBe(codes.normalise(first));
  // Neither the code nor the note is in the list or the commit, and the token went only to GitHub.
  expect(fake.file!.text).not.toContain(first.replace(/-/g, ''));
  expect(fake.file!.text).not.toContain('Kim');
  expect(fake.calls.every((c) => c.auth === 'Bearer github_pat_test')).toBe(true);
  await expect(row(page, 'Kim, Kickstarter backer')).toBeVisible();
  await expect(page.getByText(/^1 code · list version 1/)).toBeVisible();

  // A second code, published over the first list with its sha.
  const second = await newCode(page);
  expect(second).not.toBe(first);
  list = await published(fake);
  expect(list.version).toBe(2);
  expect(list.codes).toHaveLength(2);
  expect(fake.calls.filter((c) => c.method === 'PUT').at(-1)!.body.branch).toBe('pro-codes');

  // Check a Code: listed, not listed, not a code.
  await page.getByRole('button', { name: 'Check a Code' }).click();
  await dialog(page).getByLabel('Code', { exact: true }).fill(first.toLowerCase().replace(/-/g, ' '));
  await dialog(page).getByRole('button', { name: 'Check', exact: true }).click();
  await expect(page.locator('#check-result')).toHaveText(new RegExp(`^${first} is listed: added .+, for Kim, Kickstarter backer\\. Open Its Page$`));
  await dialog(page).getByLabel('Code', { exact: true }).fill('ZZZZZ-YYYYY-XXXXX-WWWWW');
  await page.keyboard.press('Enter');
  await expect(page.locator('#check-result')).toHaveText('ZZZZZ-YYYYY-XXXXX-WWWWW is not listed.');
  await dialog(page).getByLabel('Code', { exact: true }).fill('JFP1-NOPE');
  await dialog(page).getByRole('button', { name: 'Check', exact: true }).click();
  await expect(page.locator('#check-result')).toHaveText('That doesn’t look like a Jellyfesh code.');
  await page.keyboard.press('Escape');
  await expect(dialog(page)).toBeHidden();
  // The search finds a whole code too, and words in the notes.
  const search = page.getByRole('searchbox', { name: 'Search Codes' });
  await search.fill(second);
  await expect(page.getByRole('row')).toHaveCount(2);
  await expect(row(page, 'Kim')).toBeHidden();
  await search.fill('kick');
  await expect(row(page, 'Kim')).toBeVisible();
  await search.fill('');

  // The switch off: a new list says so.
  await goTo(page, 'Settings');
  await page.getByRole('switch', { name: 'Check Codes at Every Launch' }).uncheck();
  await expect(page.getByText('Published: apps stop checking codes and keep their last answer.')).toBeVisible();
  await expect(page.getByRole('switch', { name: 'Check Codes at Every Launch' })).not.toBeChecked();
  expect((await published(fake)).check_at_launch).toBe(false);

  // Remove the first code from its page: it asks first, and stays in the list as removed.
  await goTo(page, 'Codes');
  await page.getByRole('link', { name: 'Kim, Kickstarter backer' }).click();
  await expect(heading(page, 'Code for Kim, Kickstarter backer')).toBeVisible();
  await page.getByRole('button', { name: 'Remove Code…' }).click();
  await expect(dialog(page)).toContainText('It stays in the list as removed, so you can restore it.');
  await dialog(page).getByRole('button', { name: 'Cancel' }).click();
  expect((await published(fake)).version).toBe(3);
  await page.getByRole('button', { name: 'Remove Code…' }).click();
  await sayYes(page, 'Remove Code');
  await expect(message(page)).toContainText('Published: the code is removed.');
  list = await published(fake);
  const firstHash = await codes.hashCode(codes.normalise(first)!);
  expect(list.codes.find((c: any) => c.hash === firstHash)?.removed).toMatch(/^\d{4}-\d{2}-\d{2}$/);
  expect(list.check_at_launch).toBe(false);
  // Restore it, then delete it for good.
  await page.getByRole('button', { name: 'Restore Code' }).click();
  await expect(message(page)).toContainText('Published: the code is listed again.');
  expect((await published(fake)).codes.find((c: any) => c.hash === firstHash)?.removed).toBeUndefined();
  await page.getByRole('button', { name: 'Remove Code…' }).click();
  await sayYes(page, 'Remove Code');
  await page.getByRole('button', { name: 'Delete for Good…' }).click();
  await expect(dialog(page)).toContainText('This can’t be undone.');
  await sayYes(page, 'Delete for Good');
  // Back at the codes, and the message is still there.
  await expect(heading(page, 'Codes')).toBeVisible();
  await expect(message(page)).toContainText('Published: the code is deleted.');
  list = await published(fake);
  expect(list.codes.map((c: { hash: string }) => c.hash)).toEqual([await codes.hashCode(codes.normalise(second)!)]);
  await expect(page.getByText(/^1 code · list version 7/)).toBeVisible();
});

test('a code’s page: its sessions and history from the Pro server, Sign Out, expiry, limit, note, and the code again', async ({ page }) => {
  await blockEverything(page, { server: SERVER });
  const fake = await fakeGitHub(page);
  const server = await fakeServer(page);
  await page.goto(ADMIN);
  await signIn(page);
  await expect(page.getByRole('link', { name: 'Pro server: answering' })).toBeVisible();
  // A code with a limit of 2 and an expiry.
  const shown = await newCode(page, { note: 'Ana', limit: '2', expires: '2099-03-31' });
  let made = (await published(fake)).codes[0] as any;
  expect(made.devices).toBe(2);
  expect(made.expires_ms).toBe(Date.UTC(2099, 3, 1));
  expect(server.ops.find((o) => o.op === 'log')).toMatchObject({ hash: made.hash, kind: 'added' });
  // Two devices signed in, and one refused, as the server recorded them.
  device(server, made.hash, { device: '0123456789abcdef0123456789abcdef', model: 'Mac14,2', os: 'macOS 15.2', app: '0.1.1', ip: '203.0.113.7', country: 'NZ', city: 'Wellington', ago: 3 * 60_000 });
  device(server, made.hash, { device: 'fedcba9876543210fedcba9876543210', platform: 'android', os: 'Android 15', model: 'Pixel 9', app: '0.1.1', ip: '2001:db8::1', country: 'JP', city: 'Osaka', ago: 2 * DAY });
  happened(server, made.hash, { kind: 'sign_in', device: '0123456789abcdef0123456789abcdef', detail: { platform: 'macos', os: 'macOS 15.2', model: 'Mac14,2', app: '0.1.1' }, ip: '203.0.113.7', country: 'NZ', city: 'Wellington' });
  happened(server, made.hash, { kind: 'limit', device: 'aaaaaaaaaaaaaaaabbbbbbbbbbbbbbbb', detail: { platform: 'windows', os: 'Windows 11', model: 'Surface Laptop 7', app: '0.1.1' }, ip: '198.51.100.9', country: 'DE', city: 'Berlin' });
  await page.getByRole('button', { name: 'Reload' }).click();
  await expect(message(page)).toContainText('Reloaded from GitHub.');
  await goTo(page, 'Codes');
  await expect(row(page, 'Ana')).toContainText('2 of 2');
  await expect(row(page, 'Ana')).toContainText('Active');
  await expect(row(page, 'Ana')).toContainText('3 minutes ago');
  await page.getByRole('link', { name: 'Ana', exact: true }).click();
  await expect(heading(page, 'Code for Ana')).toBeVisible();
  await expect(page.locator('#details')).toContainText('After 31 Mar 2099 (UTC)');
  await expect(page.locator('#details')).toContainText('2 of 2');
  // Every device with all it said, and when it was last used.
  const mac = row(page, 'Mac14,2');
  await expect(mac).toContainText('macOS 15.2, Jellyfesh 0.1.1');
  await expect(mac).toContainText('203.0.113.7');
  await expect(mac).toContainText('Wellington, New Zealand');
  await expect(mac).toContainText('Signed In');
  await expect(mac.locator('time[data-ago]')).toHaveText('3 minutes ago');
  await expect(mac.locator('time[data-ago]')).toHaveAttribute('title', /\d{4} at \d\d:\d\d:\d\d$/);
  await expect(row(page, 'Surface Laptop 7')).toContainText('Refused');
  const history = page.locator('#history');
  await expect(history).toContainText('Refused: the code was at its device limit');
  await expect(history).toContainText('Surface Laptop 7, Windows 11, Berlin, Germany');
  // Sign Out the phone: the server is asked, and the history says so.
  await page.getByRole('button', { name: /^Sign Out Pixel 9/ }).click();
  await sayYes(page, 'Sign Out');
  await expect(message(page)).toContainText('Signed out: Pixel 9 loses Pro at its next check.');
  expect(server.ops.find((o) => o.op === 'sign_out')).toMatchObject({ hash: made.hash, device: 'fedcba9876543210fedcba9876543210' });
  await expect(row(page, 'Pixel 9')).toContainText('Signed Out');
  await expect(history).toContainText('Signed out by you');
  // Extend the expiry, then remove it; raise the limit; change the note.
  await page.getByRole('button', { name: 'Edit Expiry' }).click();
  await page.locator('#expiry-day').fill('2099-12-31');
  await dialog(page).getByRole('button', { name: 'Save Expiry' }).click();
  await expect(message(page)).toContainText('Published: the code works through 31 Dec 2099.');
  made = (await published(fake)).codes[0];
  expect(made.expires_ms).toBe(Date.UTC(2100, 0, 1));
  expect(server.ops.filter((o) => o.op === 'log').at(-1)).toMatchObject({ kind: 'expiry', from: Date.UTC(2099, 3, 1), to: Date.UTC(2100, 0, 1) });
  // The focus is back where it was.
  await expect(page.getByRole('button', { name: 'Edit Expiry' })).toBeFocused();
  await page.getByRole('button', { name: 'Edit Expiry' }).click();
  await page.locator('#expiry-day').fill('');
  await dialog(page).getByRole('button', { name: 'Save Expiry' }).click();
  await expect(message(page)).toContainText('Published: the code no longer expires.');
  expect(((await published(fake)).codes[0] as any).expires_ms).toBeUndefined();
  await page.getByRole('button', { name: 'Edit Device Limit' }).click();
  // Not a limit: the dialog says so and stays.
  await page.locator('#limit-count').fill('0');
  await dialog(page).getByRole('button', { name: 'Save Limit' }).click();
  await expect(dialog(page).getByRole('alert')).toHaveText('A device limit is a whole number from 1 to 1000, or empty for none.');
  await page.locator('#limit-count').fill('5');
  await dialog(page).getByRole('button', { name: 'Save Limit' }).click();
  await expect(message(page)).toContainText('Published: the code may be signed in on 5 devices.');
  expect(((await published(fake)).codes[0] as any).devices).toBe(5);
  expect(server.ops.filter((o) => o.op === 'log').at(-1)).toMatchObject({ kind: 'limit_changed', from: 2, to: 5 });
  await page.getByRole('button', { name: 'Edit Note' }).click();
  await page.locator('#note-text').fill('Ana Lima');
  await dialog(page).getByRole('button', { name: 'Save Note' }).click();
  await expect(heading(page, 'Code for Ana Lima')).toBeVisible();
  expect(fake.file!.text).not.toContain('Ana');
  // As it was: nothing is published.
  const version = (await published(fake)).version;
  await page.getByRole('button', { name: 'Edit Note' }).click();
  await dialog(page).getByRole('button', { name: 'Save Note' }).click();
  await expect(message(page)).toContainText('The note is as it was.');
  expect((await published(fake)).version).toBe(version);
  // Show the code again.
  await page.getByRole('button', { name: 'Show Code' }).click();
  await expect(page.locator('#shown-code')).toHaveText(shown);
  // The server down: the page says so; changes to the list still publish.
  server.fail = 503;
  await page.getByRole('link', { name: 'Codes', exact: true }).first().click();
  await page.getByRole('button', { name: 'Reload' }).click();
  await expect(page.getByRole('link', { name: 'Pro server: no answer' })).toBeVisible();
  await page.getByRole('link', { name: 'Ana Lima', exact: true }).click();
  await expect(page.locator('#sessions')).toContainText('The Pro server answered 503 (down).');
  await expect(page.locator('#sessions').getByRole('button', { name: 'Try Again' })).toBeVisible();
  // The code isn't shown any more: its page was left.
  await expect(page.locator('#shown-code')).toBeHidden();
  await page.getByRole('button', { name: 'Edit Device Limit' }).click();
  await page.locator('#limit-count').fill('4');
  await dialog(page).getByRole('button', { name: 'Save Limit' }).click();
  await expect(message(page)).toContainText(/didn’t record it in the history/);
  expect(((await published(fake)).codes[0] as any).devices).toBe(4);
  // It answers again.
  server.fail = null;
  await page.locator('#sessions').getByRole('button', { name: 'Try Again' }).click();
  await expect(row(page, 'Mac14,2')).toBeVisible();
});

test('a list made earlier opens with its notes; another key’s list is refused', async ({ page }) => {
  const fake = await fakeGitHub(page);
  const key = await codes.signingKey(TEST_SECRET, 3);
  const hash = await codes.hashCode(codes.normalise('7K3QF-9XH2M-R4TWZ-0CBND')!);
  const old = { hash, added: '2026-12-05', note: await codes.sealNote(key.noteKey, hash, 'Sato') };
  fake.file = { text: await codes.signList(codes.payloadText({ version: 9, updated_ms: Date.UTC(2026, 11, 5), check_at_launch: true, codes: [old] }), key), sha: 'old' };
  await page.goto(ADMIN);
  await signIn(page);
  await expect(page.getByText(/^1 code · list version 9/)).toBeVisible();
  // v0.1.0's format: Settings says the next change publishes format 2.
  await goTo(page, 'Settings');
  await expect(page.getByText(/^This list is in v0\.1\.0’s format/)).toBeVisible();
  // Its code was never kept, and with no lock it can't have a limit.
  await goTo(page, 'Codes');
  await expect(row(page, 'Sato')).toContainText('No lock');
  await page.getByRole('link', { name: /^Sato/ }).click();
  await expect(page.getByText('This code was added before codes were kept in the list, so it can’t be shown again.')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Edit Device Limit' })).toBeDisabled();
  await page.getByRole('link', { name: 'Codes', exact: true }).first().click();
  // A conflict: the list changed on GitHub meanwhile. The dialog says so, and nothing is lost.
  fake.file.sha = 'changed-elsewhere';
  await page.getByRole('button', { name: 'New Code' }).first().click();
  await dialog(page).getByLabel('Note').fill('Mira');
  await dialog(page).getByRole('button', { name: 'Add Code' }).click();
  await expect(dialog(page).getByRole('alert')).toHaveText(/^The list changed on GitHub since this page read it\. Reload, then try again/);
  await expect(dialog(page).getByLabel('Note')).toHaveValue('Mira');
  await dialog(page).getByRole('button', { name: 'Cancel' }).click();
  await page.getByRole('button', { name: 'Reload' }).click();
  await expect(message(page)).toContainText('Reloaded from GitHub.');
  await newCode(page);
  await expect(page.getByText(/^2 codes · list version 10/)).toBeVisible();
  // Now format 2, the earlier entry as it was.
  const list = await published(fake);
  expect(list.format).toBe(2);
  expect(list.codes.find((c: any) => c.hash === hash)).toEqual(old);
  await goTo(page, 'Settings');
  await expect(page.getByText(/^This list is in v0\.1\.0’s format/)).toBeHidden();

  // A list signed by a key the site doesn't know can't be changed here.
  const stranger = await codes.signingKey('09'.repeat(32), 3);
  fake.file = { text: await codes.signList(codes.payloadText({ version: 1, updated_ms: 1, check_at_launch: true, codes: [] }), stranger), sha: 's' };
  await page.goto(ADMIN);
  await page.reload();
  await signIn(page);
  await expect(page.getByRole('alert')).toHaveText(/has a signature that doesn’t match, so it can’t be changed from here/);
  await expect(heading(page, 'Overview')).toBeHidden();
});

test('a bad token, a key the apps don’t know, and a token kept only in this tab’s memory', async ({ page }) => {
  const fake = await fakeGitHub(page);
  await page.goto(ADMIN);
  fake.fail = { status: 401, message: 'Bad credentials' };
  await signIn(page);
  await expect(page.getByRole('alert')).toHaveText(/^GitHub didn’t accept this token/);
  await signIn(page, { secret: '09'.repeat(32) });
  await expect(page.getByRole('alert')).toHaveText(/not one of the public keys this site was built with/);
  await signIn(page);
  await expect(heading(page, 'Overview')).toBeVisible();
  // Neither the token nor the key is stored, not even for the session: other pages of the site's
  // address (Jellyfesh Web at /app/) could read sessionStorage in this tab.
  expect(await storedText(page)).not.toContain('github_pat_test');
  expect(await storedText(page)).not.toContain(TEST_SECRET);
  await page.getByRole('button', { name: 'Sign Out' }).click();
  await expect(page.getByRole('button', { name: 'Open', exact: true })).toBeVisible();
  await expect(page.getByLabel('GitHub Token')).toHaveValue('');
  await expect(page.getByText(/^A token is remembered on this device/)).toBeHidden();
});

test('Open pressed before the site’s settings have come waits for them', async ({ page }) => {
  await fakeGitHub(page);
  let come = () => {};
  const settings = new Promise<void>((done) => (come = done));
  await page.route(`${ADMIN}config.json`, async (route) => {
    await settings;
    await route.fallback();
  });
  await page.goto(ADMIN);
  await signIn(page);
  await page.waitForTimeout(300);
  await expect(page.getByRole('alert')).toHaveCount(0);
  await expect(heading(page, 'Overview')).toBeHidden();
  come();
  await expect(heading(page, 'Overview')).toBeVisible();
});

test('Remember keeps the token only sealed, and the next visit opens it with the signing key', async ({ page }) => {
  const fake = await fakeGitHub(page);
  await page.goto(ADMIN);
  // A token an earlier build kept as text is forgotten.
  await page.evaluate(() => {
    localStorage.setItem('jellyfesh-pro-codes-token', 'github_pat_old');
    sessionStorage.setItem('jellyfesh-pro-codes-token', 'github_pat_old');
  });
  await page.reload();
  // The page's script does it as it starts, which may be after the page has loaded.
  await expect.poll(() => storedText(page)).not.toContain('github_pat_old');

  await signIn(page, { remember: true });
  await expect(heading(page, 'Overview')).toBeVisible();
  const sealed = (await page.evaluate(() => localStorage.getItem('jellyfesh-pro-codes-token-sealed')))!;
  expect(sealed).toBeTruthy();
  expect(await storedText(page)).not.toContain('github_pat_test');
  expect(await storedText(page)).not.toContain(TEST_SECRET);
  // Sealed with the signing key's token key, as the unit tests open it.
  expect(await codes.openToken((await codes.signingKey(TEST_SECRET, 3)).tokenKey, sealed)).toBe('github_pat_test');

  // The next visit: the signing key alone opens it.
  await page.getByRole('button', { name: 'Sign Out' }).click();
  await expect(page.getByText(/^A token is remembered on this device/)).toBeVisible();
  await expect(page.getByLabel('GitHub Token')).toHaveValue('');
  await expect(page.getByLabel('Remember the Token on This Device')).toBeChecked();
  const before = fake.calls.length;
  await page.getByLabel('Signing Key').fill(TEST_SECRET);
  await page.getByRole('button', { name: 'Open', exact: true }).click();
  await expect(heading(page, 'Overview')).toBeVisible();
  expect(fake.calls.length).toBeGreaterThan(before);
  expect(fake.calls.slice(before).every((c) => c.auth === 'Bearer github_pat_test')).toBe(true);
  expect(await page.evaluate(() => localStorage.getItem('jellyfesh-pro-codes-token-sealed'))).toBe(sealed);

  // Forget Token, in Settings.
  await goTo(page, 'Settings');
  await page.getByRole('button', { name: 'Forget Token' }).click();
  await expect(message(page)).toContainText('The token is no longer remembered on this device.');
  expect(await page.evaluate(() => localStorage.getItem('jellyfesh-pro-codes-token-sealed'))).toBeNull();
  await expect(page.getByRole('button', { name: 'Forget Token' })).toBeHidden();
});

test('a remembered token that doesn’t open, or that GitHub refuses, is forgotten; so is one Forget Token drops', async ({ page }) => {
  const fake = await fakeGitHub(page);
  const sealedNow = () => page.evaluate(() => localStorage.getItem('jellyfesh-pro-codes-token-sealed'));
  const openWithKeyOnly = async () => {
    await page.getByLabel('Signing Key').fill(TEST_SECRET);
    await page.getByRole('button', { name: 'Open', exact: true }).click();
  };
  await page.goto(ADMIN);
  await signIn(page, { remember: true });
  await expect(heading(page, 'Overview')).toBeVisible();

  // Changed where it is kept: it no longer opens, so it is forgotten and the token is asked for.
  await page.evaluate(() => {
    const bytes = Uint8Array.from(atob(localStorage.getItem('jellyfesh-pro-codes-token-sealed')!), (c) => c.charCodeAt(0));
    bytes[bytes.length - 1] ^= 1;
    localStorage.setItem('jellyfesh-pro-codes-token-sealed', btoa(String.fromCharCode(...bytes)));
  });
  await page.getByRole('button', { name: 'Sign Out' }).click();
  await openWithKeyOnly();
  await expect(page.getByRole('alert')).toHaveText(/^The remembered token didn’t open with this signing key/);
  expect(await sealedNow()).toBeNull();
  await expect(page.getByText(/^A token is remembered on this device/)).toBeHidden();

  // Sealed with another signing key: forgotten the same way.
  const other = await codes.sealToken((await codes.signingKey('09'.repeat(32), 3)).tokenKey, 'github_pat_other');
  await page.evaluate((value) => localStorage.setItem('jellyfesh-pro-codes-token-sealed', value), other);
  await page.reload();
  await openWithKeyOnly();
  await expect(page.getByRole('alert')).toHaveText(/^The remembered token didn’t open with this signing key/);
  expect(await sealedNow()).toBeNull();

  // GitHub no longer takes it: forgotten too.
  await signIn(page, { remember: true });
  await expect(heading(page, 'Overview')).toBeVisible();
  await page.getByRole('button', { name: 'Sign Out' }).click();
  await expect(page.getByRole('button', { name: 'Open', exact: true })).toBeVisible();
  fake.fail = { status: 401, message: 'Bad credentials' };
  await openWithKeyOnly();
  await expect(page.getByRole('alert')).toHaveText(/The remembered token was forgotten: paste a new one\.$/);
  expect(await sealedNow()).toBeNull();

  // Forget Token before signing in.
  await page.evaluate((value) => localStorage.setItem('jellyfesh-pro-codes-token-sealed', value), other);
  await page.reload();
  await page.getByRole('button', { name: 'Forget Token' }).click();
  await expect(message(page)).toContainText('The token is no longer remembered on this device.');
  expect(await sealedNow()).toBeNull();
  await expect(page.getByText(/^A token is remembered on this device/)).toBeHidden();
});

test('without a server everything about the codes works, and each page says what the server would add', async ({ page }) => {
  const fake = await fakeGitHub(page);
  await sample(fake, null);
  await page.goto(ADMIN);
  await signIn(page);
  await expect(page.getByRole('link', { name: 'No Pro server yet' })).toBeVisible();
  await expect(page.getByRole('heading', { name: 'See Where Each Code Is Used' })).toBeVisible();
  // The list's own numbers.
  await expect(page.locator('.tile').filter({ hasText: 'Active Codes' })).toContainText('5');
  await expect(page.locator('.tile').filter({ hasText: 'Expire Within 14 Days' })).toContainText('1');
  for (const name of ['Sessions', 'Activity']) {
    await goTo(page, name);
    await expect(page.getByRole('heading', { name: 'No Pro Server Yet' })).toBeVisible();
  }
  await goTo(page, 'Codes');
  await expect(row(page, 'Ana Lima')).toContainText('— of 3');
  await newCode(page, { note: 'Mira' });
  await page.getByRole('link', { name: 'Mira', exact: true }).click();
  await expect(page.locator('#sessions')).toContainText('No Pro server');
  await page.getByRole('button', { name: 'Remove Code…' }).click();
  await sayYes(page, 'Remove Code');
  await expect(message(page)).toContainText('Published: the code is removed. Apps see it within about 5 minutes.');
  expect((await published(fake)).codes).toHaveLength(7);
});

test('the Overview counts what the server says, and names what is worth a look', async ({ page }) => {
  const fake = await fakeGitHub(page);
  const server = await fakeServer(page, { url: DEPLOYED, github: fake });
  const hash = await sample(fake, server, { named: true });
  await page.goto(ADMIN);
  await signIn(page);
  const tile = (name: string) => page.locator('.tile').filter({ hasText: name }).locator('.tile-value');
  await expect(tile('Active Codes')).toHaveText('5');
  await expect(tile('Signed-In Devices')).toHaveText('10');
  await expect(tile('Used in 24 Hours')).toHaveText('6');
  await expect(tile('Used in 7 Days')).toHaveText('10');
  await expect(page.getByRole('table', { name: 'Devices by system' }).getByRole('row', { name: /macOS/ })).toContainText('3');
  await expect(page.getByRole('table', { name: 'Devices by country' }).getByRole('row', { name: /New Zealand/ })).toContainText('Wellington, Auckland');
  // The one that is over its limit opens from here.
  const look = page.locator('#look');
  await expect(look).toContainText('佐藤さん: works through');
  await expect(look).toContainText('First tester: made before v0.1.1, without a lock');
  await look.getByRole('link', { name: /^Kim, Kickstarter backer: signed in on 2 devices, but its limit is 1/ }).click();
  await expect(heading(page, 'Code for Kim, Kickstarter backer')).toBeVisible();
  await expect(page).toHaveURL(new RegExp(`#/codes/${hash.kim}$`));
  // The device that signed in last is the one over it.
  await expect(row(page, 'ASUS ROG Zephyrus G14')).toContainText('Over the Limit');
  await expect(row(page, 'LENOVO 21CB00A2US')).toContainText('Signed In');
  await page.getByRole('button', { name: 'Sign Out All…' }).click();
  await sayYes(page, 'Sign Out All');
  await expect(message(page)).toContainText('Signed out: 2 devices lose Pro at their next check.');
  expect(server.ops.filter((o) => o.op === 'sign_out')).toEqual([expect.objectContaining({ hash: hash.kim, all: true })]);
  await expect(row(page, 'LENOVO 21CB00A2US')).toContainText('Signed Out');

  // The chart's numbers with the keyboard, and as a table.
  await goTo(page, 'Overview');
  const chart = page.locator('#overview-uses');
  await chart.focus();
  await page.keyboard.press('End');
  const today = server.daily.filter((d) => d.day === new Date().toISOString().slice(0, 10)).reduce((n, d) => n + d.uses, 0);
  await expect(chart.locator('.tip')).toContainText(`${today} uses`);
  await expect(chart.locator('.tip')).toContainText('macOS');
  await page.keyboard.press('Escape');
  await expect(chart.locator('.tip')).toBeHidden();
  await page.getByRole('button', { name: 'Show Table' }).click();
  await expect(page.getByRole('group', { name: 'Uses on each of the last 30 days' }).getByRole('row')).toHaveCount(31);
  await expect(page.getByRole('button', { name: 'Show Chart' })).toBeFocused();
});

test('Sessions: every device of every code, found by words and filters, and signed out', async ({ page }) => {
  const fake = await fakeGitHub(page);
  const server = await fakeServer(page, { url: DEPLOYED, github: fake });
  const hash = await sample(fake, server, { named: true });
  // More than a page of the server's: the panel asks for all of them.
  for (let i = 0; i < 60; i++) device(server, hash.noah, { device: (0x1000 + i).toString(16).padStart(32, '0'), platform: 'linux', os: 'Ubuntu 26.04', model: `Studio ${i + 1}`, country: 'DE', city: 'Berlin', ip: '192.0.2.200', ago: 10 * DAY + i * 60_000 });
  await page.goto(`${ADMIN}#/sessions`);
  await signIn(page);
  await expect(heading(page, 'Sessions')).toBeVisible();
  // 72 devices, one refused among them: 50 are shown, then the rest.
  await expect(page.locator('#sessions-line')).toHaveText('72 sessions: 70 signed in, 2 not');
  await expect(page.locator('#sessions-results').getByRole('row')).toHaveCount(51);
  await page.getByRole('button', { name: 'Show More' }).click();
  await expect(page.locator('#sessions-results').getByRole('row')).toHaveCount(73);
  const surface = row(page, 'Surface Laptop 7');
  await expect(surface).toContainText('Windows 11 (10.0.26100), Jellyfesh 0.1.2');
  await expect(surface).toContainText('佐藤さん');
  await expect(surface).toContainText('Osaka, Japan');
  await expect(surface).toContainText('198.51.100.24');
  await expect(surface).toContainText('41 minutes ago');
  await expect(row(page, 'samsung SM-S911B')).toContainText('Refused');
  await expect(row(page, 'Dell Inc. OptiPlex 7090')).toContainText('Signed Out');

  // Words, in the note, the device, the place or the address; the field keeps the focus.
  const search = page.getByRole('searchbox', { name: 'Search Sessions' });
  await search.pressSequentially('osaka');
  await expect(page.locator('#sessions-line')).toHaveText('2 sessions: 2 signed in, 0 not');
  await expect(search).toBeFocused();
  await search.fill('nothing like this');
  await expect(page.getByText('No session matches.')).toBeVisible();
  await page.getByRole('button', { name: 'Clear Filters' }).last().click();
  await expect(search).toHaveValue('');
  // Each filter, and together.
  await page.getByRole('button', { name: '7 Days' }).click();
  await expect(page.locator('#sessions-line')).toHaveText('11 sessions: 10 signed in, 1 not');
  await page.getByRole('combobox', { name: 'System' }).selectOption({ label: 'Android' });
  await expect(page.locator('#sessions-line')).toHaveText('3 sessions: 2 signed in, 1 not');
  await page.getByRole('combobox', { name: 'Place' }).selectOption({ label: 'Japan' });
  await expect(row(page, 'Sony Xperia 1 VI')).toBeVisible();
  await expect(page.locator('#sessions-line')).toHaveText('1 session: 1 signed in, 0 not');
  await page.getByRole('button', { name: 'Clear Filters' }).click();
  await page.getByRole('combobox', { name: 'State' }).selectOption({ label: 'Over the Limit' });
  await expect(page.locator('#sessions-line')).toHaveText('1 session: 1 signed in, 0 not');
  await page.getByRole('button', { name: 'Clear Filters' }).click();
  await page.getByRole('combobox', { name: 'Code' }).selectOption({ label: 'Ana Lima' });
  await expect(page.locator('#sessions-line')).toHaveText('3 sessions: 3 signed in, 0 not');

  // Sign Out one: the filters stay.
  await page.getByRole('button', { name: /^Sign Out Google Pixel 9/ }).click();
  await sayYes(page, 'Sign Out');
  await expect(message(page)).toContainText('Signed out: Google Pixel 9 loses Pro at its next check.');
  await expect(page.locator('#sessions-line')).toHaveText('3 sessions: 2 signed in, 1 not');
  expect(server.ops.find((o) => o.op === 'sign_out')).toMatchObject({ hash: hash.ana });
  // A device's code opens its page.
  await row(page, 'Pixel 9').getByRole('link', { name: 'Ana Lima' }).click();
  await expect(heading(page, 'Code for Ana Lima')).toBeVisible();
});

test('no sessions yet, a server that doesn’t answer, and one from an earlier version are told apart', async ({ page }) => {
  const fake = await fakeGitHub(page);
  const server = await fakeServer(page, { url: DEPLOYED, github: fake });
  await sample(fake, null, { named: true });
  await page.goto(`${ADMIN}#/sessions`);
  await signIn(page);
  await expect(page.getByRole('heading', { name: 'No Sessions Yet' })).toBeVisible();
  await goTo(page, 'Activity');
  await expect(page.getByText('No uses in these 30 days.')).toBeVisible();
  await expect(page.getByText('Nothing has happened yet.')).toBeVisible();
  // It stops answering: what it said before stays, under why there is nothing newer.
  server.fail = 503;
  await page.getByRole('button', { name: 'Reload' }).click();
  await expect(page.getByText('The Pro server didn’t answer.').first()).toBeVisible();
  await expect(page.getByText('The Pro server answered 503 (down).').first()).toBeVisible();
  await expect(page.getByRole('link', { name: 'Pro server: no answer' })).toBeVisible();
  // Nothing answers at all.
  await page.route(`${DEPLOYED}/**`, (route) => route.abort('connectionrefused'));
  await goTo(page, 'Server');
  await expect(page.locator('#server-in-use')).toContainText('Not Answering');
  await expect(page.locator('#server-in-use')).toContainText('The Pro server could not be reached.');
  // One deployed before v0.1.2: it doesn't know the question.
  await page.unroute(`${DEPLOYED}/**`);
  await blockEverything(page);
  await page.route(`${DEPLOYED}/v1/admin`, (route) => route.fulfill({ status: 400, contentType: 'application/json', headers: { 'access-control-allow-origin': '*' }, body: '{"error":"unknown-op"}' }));
  await goTo(page, 'Sessions');
  await page.getByRole('button', { name: 'Try Again' }).click();
  await expect(page.getByText('The Pro server is from an earlier version and can’t answer this. Deploy it again (the Server page).')).toBeVisible();
});

test('Activity: uses and devices per day, by period, system and code, and the whole history', async ({ page }) => {
  const fake = await fakeGitHub(page);
  const server = await fakeServer(page, { url: DEPLOYED, github: fake });
  // Older than all the rest: they come last.
  const ana = await codes.hashCode(codes.normalise(SAMPLE.ana)!);
  for (let i = 45; i > 0; i--) happened(server, ana, { kind: 'note', at_ms: Date.now() - 60 * DAY - i * 60_000 });
  const hash = await sample(fake, server, { named: true });
  await page.goto(`${ADMIN}#/activity`);
  await signIn(page);
  const total = (days: number, of: (d: { hash: string; platform: string }) => boolean = () => true) => {
    const from = new Date(Date.now() - (days - 1) * DAY).toISOString().slice(0, 10);
    return server.daily.filter((d) => d.day >= from && of(d)).reduce((n, d) => n + d.uses, 0);
  };
  const uses = page.locator('#uses');
  await expect(uses).toContainText(`${total(30)} uses on`);
  await page.getByRole('button', { name: '7 Days' }).click();
  await expect(uses).toContainText(`${total(7)} uses on`);
  await expect(page.getByRole('button', { name: '7 Days' })).toHaveAttribute('aria-pressed', 'true');
  await page.getByRole('button', { name: '90 Days' }).click();
  await expect(uses).toContainText(`${total(90)} uses on`);
  await page.getByRole('combobox', { name: 'System' }).selectOption({ label: 'Windows' });
  await expect(uses).toContainText(`${total(90, (d) => d.platform === 'windows')} uses on`);
  await page.getByRole('combobox', { name: 'System' }).selectOption({ label: 'All Systems' });
  await page.getByRole('combobox', { name: 'Code' }).selectOption({ label: 'Ana Lima' });
  await expect(uses).toContainText(`${total(90, (d) => d.hash === hash.ana)} uses on`);
  // The history of the same code: the server's pages (twenty each here), one after the other.
  const history = page.locator('#history').getByRole('listitem');
  const more = page.locator('#history').getByRole('button', { name: 'Show More' });
  await expect(history.first()).toContainText('Signed in');
  await expect(history).toHaveCount(20);
  await more.click();
  await expect(history).toHaveCount(40);
  await more.click();
  await expect(history).toHaveCount(48);
  await expect(more).toBeHidden();
  await page.getByRole('combobox', { name: 'Code or Account' }).selectOption({ label: 'Codes and Accounts' });
  await expect(page.locator('#history')).toContainText('Refused: the code was at its device limit');
});

test('a code without a lock gets one from the code itself, or from the devices the owner knows, or a replacement', async ({ page }) => {
  const fake = await fakeGitHub(page);
  const server = await fakeServer(page, { url: DEPLOYED, github: fake });
  const text = codes.normalise(SAMPLE.old)!;
  const lock = await codes.lockOf(text);
  const [first, second] = [await entry(SAMPLE.old, { note: 'First tester', lock: false, kept: false }), await entry(SAMPLE.ana, { note: 'Second tester', lock: false, kept: false })];
  const secondLock = await codes.lockOf(codes.normalise(SAMPLE.ana)!);
  await publishList(fake, [first, second], { version: 3, server: { url: DEPLOYED, keys: SERVER_KEY } });
  device(server, first.hash, { device: '11'.repeat(16), model: 'Mac14,2', lock });
  device(server, first.hash, { device: '22'.repeat(16), model: 'Someone else’s', platform: 'windows', os: 'Windows 11', lock: 'f'.repeat(64) });
  device(server, second.hash, { device: '33'.repeat(16), model: 'Pixel 9', platform: 'android', os: 'Android 16', lock: secondLock });
  await page.goto(ADMIN);
  await signIn(page);
  await expect(page.locator('#look')).toContainText('2 codes were made before v0.1.1, without a lock');
  await goTo(page, 'Codes');
  await page.getByRole('link', { name: /^First tester/ }).click();
  await expect(page.getByRole('heading', { name: 'This Code Has No Lock' })).toBeVisible();
  // Another code, then the code itself: its holder's device stays, the other one is signed out.
  await page.getByRole('button', { name: 'Add the Lock…' }).click();
  await dialog(page).getByLabel('Code').fill(SAMPLE.kim);
  await dialog(page).getByRole('button', { name: 'Add the Lock' }).click();
  await expect(dialog(page).getByRole('alert')).toHaveText('That is another code: its fingerprint isn’t this one’s.');
  await dialog(page).getByLabel('Code').fill(SAMPLE.old.toLowerCase());
  await dialog(page).getByRole('button', { name: 'Add the Lock' }).click();
  await expect(message(page)).toContainText('Published: the code has its lock and its copy. It can have a device limit now. 1 device that showed something else is signed out.');
  const locked = (await published(fake)).codes.find((c: any) => c.hash === first.hash) as any;
  expect(locked.lock).toBe(lock);
  expect(server.ops.filter((o) => o.op === 'log').at(-1)).toMatchObject({ hash: first.hash, kind: 'locked' });
  await expect(page.getByRole('heading', { name: 'This Code Has No Lock' })).toBeHidden();
  await expect(row(page, 'Someone else’s')).toContainText('Signed Out');
  await expect(row(page, 'Mac14,2')).toContainText('Signed In');
  await page.getByRole('button', { name: 'Show Code' }).click();
  await expect(page.locator('#shown-code')).toHaveText(SAMPLE.old);
  await expect(page.getByRole('button', { name: 'Edit Device Limit' })).toBeEnabled();

  // The other one: a replacement carries its note, and the devices' own lock is offered.
  await page.getByRole('link', { name: 'Codes', exact: true }).first().click();
  await page.getByRole('link', { name: /^Second tester/ }).click();
  await page.getByRole('button', { name: 'Make a Replacement…' }).click();
  await expect(dialog(page).getByLabel('Note')).toHaveValue('Second tester');
  await dialog(page).getByRole('button', { name: 'Cancel' }).click();
  await page.getByRole('button', { name: 'Lock to These Devices…' }).click();
  await expect(dialog(page)).toContainText('Only do this if you know that the device is the holder’s');
  await sayYes(page, 'Lock the Code');
  await expect(message(page)).toContainText('Published: the code has its lock. It can have a device limit now.');
  const other = (await published(fake)).codes.find((c: any) => c.hash === second.hash) as any;
  expect(other.lock).toBe(secondLock);
  expect(other.code).toBeUndefined();
  // Neither change touched what else the list says.
  expect((await published(fake)).server).toEqual({ url: DEPLOYED, keys: SERVER_KEY });
});

test.describe('setting the server up', () => {
  const step = (page: Page, name: string) => page.locator(`#step-${name}`);
  const state = (page: Page, name: string) => step(page, name).locator('.step-state');

  test('from the first step to a server the apps know, all from the panel', async ({ page }) => {
    await page.clock.install();
    const fake = await fakeGitHub(page);
    await publishList(fake, [await entry(SAMPLE.ana, { note: 'Ana Lima', devices: 3 })], { version: 5 });
    await page.goto(ADMIN);
    await signIn(page);
    await page.getByRole('link', { name: 'Set Up the Pro Server' }).click();
    await expect(heading(page, 'Server')).toBeVisible();
    await expect(page.locator('#page-line')).toHaveText('Set-up: 0 of 5 steps done');
    // 1 and 2: what is made on Cloudflare and GitHub, with the way there.
    await expect(step(page, 'token')).toHaveAttribute('open', '');
    await expect(step(page, 'token').getByRole('link', { name: 'Open the Token Form' })).toHaveAttribute('href', /^https:\/\/dash\.cloudflare\.com\/\?to=\/:account\/api-tokens/);
    await expect(step(page, 'secrets')).toContainText('Not Set');
    await expect(step(page, 'secrets').getByRole('link', { name: 'New Secret' }).first()).toHaveAttribute('href', 'https://github.com/owner/jellyfesh/settings/secrets/actions/new');
    await expect(page.locator('#step-deploy')).not.toHaveAttribute('open', '');
    // Where it should run, and no field for the Cloudflare token.
    await expect(page.getByRole('radio', { name: 'On Cloudflare Recommended' })).toBeChecked();
    await expect(page.locator('#page input:not([type="radio"])')).toHaveCount(0);
    fake.secrets.CLOUDFLARE_API_TOKEN = '2026-12-28T09:12:00Z';
    await step(page, 'secrets').getByRole('button', { name: 'Check Again' }).click();
    await expect(state(page, 'secrets')).toHaveText('To do');
    await expect(step(page, 'secrets').getByText('Not Set')).toHaveCount(1);
    fake.secrets.CLOUDFLARE_ACCOUNT_ID = '2026-12-28T09:14:00Z';
    await step(page, 'secrets').getByRole('button', { name: 'Check Again' }).click();
    await expect(state(page, 'secrets')).toHaveText('Done');
    await expect(state(page, 'token')).toHaveText('Done');
    await expect(page.locator('#page-line')).toHaveText('Set-up: 2 of 5 steps done');

    // 3: the deploy, started and followed here.
    await step(page, 'deploy').getByRole('button', { name: 'Start the Deploy' }).click();
    await expect(message(page)).toContainText('The deploy started. This page follows it.');
    expect(fake.calls.find((c) => c.method === 'POST' && c.path.endsWith('/dispatches'))?.body).toEqual({ ref: 'main', return_run_details: true });
    await expect(state(page, 'deploy')).toHaveText('Running');
    const steps = step(page, 'deploy').getByRole('list', { name: 'The deploy’s steps' }).getByRole('listitem');
    await expect(steps.first()).toHaveText('Test the server: Running');
    deploying(fake.runs[0]);
    await page.clock.runFor(16_000);
    await expect(steps.filter({ hasText: 'Are the Cloudflare secrets set?' })).toHaveText('Are the Cloudflare secrets set?: Done');
    await expect(steps.filter({ hasText: /^The settings the Worker gets/ })).toHaveText('The settings the Worker gets: Running');
    const server = await fakeServer(page, { url: DEPLOYED, github: fake });
    deployed(fake.runs[0]);
    await page.clock.runFor(16_000);
    await expect(state(page, 'deploy')).toHaveText('Done');

    // 4: its address and key, from the deploy's notice, into the signed list.
    await expect(step(page, 'use')).toContainText(DEPLOYED);
    await expect(step(page, 'use')).toContainText(SERVER_KEY);
    await step(page, 'use').getByRole('button', { name: 'Use This Server' }).click();
    await expect(message(page)).toContainText('Published: the list names the server. Apps learn it at their next launch.');
    const list = await published(fake);
    expect(list.server).toEqual({ url: DEPLOYED, keys: SERVER_KEY });
    expect(list.version).toBe(6);
    expect(list.codes).toHaveLength(1);
    expect(fake.calls.filter((c) => c.method === 'PUT').at(-1)!.body.message).toBe('Pro codes: the Pro server named');

    // 5: the test runs by itself, and everything is right.
    await expect(state(page, 'test')).toHaveText('Done');
    const inUse = page.locator('#server-in-use');
    await expect(inUse).toContainText('Answering');
    await expect(inUse).toContainText('Its public key is the one in the list');
    await expect(inUse).toContainText('It takes requests from this page.');
    await expect(inUse).toContainText('It accepts your signing key.');
    await expect(inUse).toContainText('It reads the newest list (version 6).');
    await expect(page.locator('#page-line')).toHaveText('Set up and working');
    await expect(page.getByRole('heading', { name: 'What the Apps Do' })).toBeVisible();
    // The other pages ask it now.
    device(server, list.codes[0].hash, { device: '11'.repeat(16) });
    await goTo(page, 'Sessions');
    await expect(row(page, 'Mac14,2')).toContainText('Ana Lima');
    // The token never went anywhere but to GitHub, and what GitHub gives nobody's token was asked without it.
    expect(fake.calls.filter((c) => c.path.includes('/annotations')).every((c) => c.auth === undefined)).toBe(true);
    // The next change to a code keeps the server named.
    await goTo(page, 'Codes');
    await newCode(page);
    expect((await published(fake)).server).toEqual({ url: DEPLOYED, keys: SERVER_KEY });

    // Stop using it: the list names none.
    await goTo(page, 'Server');
    await page.getByRole('button', { name: 'Stop Using This Server…' }).click();
    await sayYes(page, 'Stop Using It');
    await expect(message(page)).toContainText('Published: the list names no server any more.');
    expect((await published(fake)).server).toBeNull();
    await expect(page.locator('#server-in-use')).toBeHidden();
    await expect(step(page, 'use').getByRole('button', { name: 'Use This Server' })).toBeVisible();
  });

  test('with a token for the codes only, the page links to GitHub and takes the address by hand', async ({ page }) => {
    const fake = await fakeGitHub(page);
    fake.may = { secrets: false, actions: false };
    await page.goto(`${ADMIN}#/server`);
    await signIn(page);
    await expect(state(page, 'secrets')).toHaveText('Unknown');
    await expect(step(page, 'secrets')).toContainText('it lacks Secrets: Read-only');
    await expect(page.locator('#permissions')).toContainText('Not Allowed');
    // It may not start the deploy: the step says where the owner does it.
    await step(page, 'deploy').getByRole('button', { name: 'Start the Deploy' }).click();
    await expect(step(page, 'deploy')).toContainText('This GitHub token may not start workflows: it needs Actions: Read and write on this repository.');
    await expect(step(page, 'deploy')).toContainText('Start it on GitHub instead');
    await expect(step(page, 'deploy').getByRole('link', { name: 'Open the Workflow on GitHub' })).toHaveAttribute('href', 'https://github.com/owner/jellyfesh/actions/workflows/pro-server.yml');
    // The owner started it there, but one secret was missing.
    const run = newRun();
    leftOut(run, ['CLOUDFLARE_ACCOUNT_ID']);
    fake.runs = [run];
    await step(page, 'deploy').getByRole('button', { name: 'Check Again' }).click();
    await expect(step(page, 'secrets')).toContainText('Not set at the last run');
    await expect(state(page, 'secrets')).toHaveText('To do');
    await expect(step(page, 'deploy')).toContainText('deployed nothing: CLOUDFLARE_ACCOUNT_ID was not set.');
    // They may have added it since, which this token can't see: the deploy can still be started.
    await expect(step(page, 'deploy').getByRole('button', { name: 'Start the Deploy' })).toBeEnabled();

    // By hand: one over http, one where nothing answers, one that says another key, then the right one.
    const server = await fakeServer(page, { url: DEPLOYED, github: fake });
    await page.locator('#step-use-title').click();
    await step(page, 'use').getByRole('button', { name: 'Enter Them by Hand…' }).click();
    const save = dialog(page).getByRole('button', { name: 'Use This Server' });
    await dialog(page).getByLabel('Address').fill('http://jellyfesh-pro.example-owner.workers.dev');
    await dialog(page).getByLabel('Public Key').fill(SERVER_KEY);
    await save.click();
    await expect(dialog(page).getByRole('alert')).toContainText('The address is https:// and a host, without a path');
    await dialog(page).getByLabel('Address').fill('https://pro.example.org');
    await save.click();
    await expect(dialog(page).getByRole('alert')).toContainText('Nothing was published. The Pro server could not be reached.');
    await dialog(page).getByLabel('Address').fill(`${DEPLOYED}/`);
    await dialog(page).getByLabel('Public Key').fill(`1:${'0'.repeat(64)}`);
    await save.click();
    await expect(dialog(page).getByRole('alert')).toContainText('Nothing was published: the server at jellyfesh-pro.example-owner.workers.dev has another public key');
    expect(fake.file).toBeNull();
    await dialog(page).getByLabel('Public Key').fill(SERVER_KEY);
    server.fail = 502;
    await save.click();
    await expect(dialog(page).getByRole('alert')).toContainText('A new address can take a few minutes to work.');
    server.fail = null;
    await save.click();
    // There was no list: this makes it, with no code and the server named.
    await expect(message(page)).toContainText('Published: the list names the server.');
    expect(await published(fake)).toMatchObject({ version: 1, codes: [], server: { url: DEPLOYED, keys: SERVER_KEY } });
    await expect(page.locator('#server-in-use')).toContainText('It accepts your signing key.');
  });

  test('a deploy that failed says what to do, and a newer one with another key is named again', async ({ page }) => {
    const fake = await fakeGitHub(page);
    await publishList(fake, [], { server: { url: DEPLOYED, keys: SERVER_KEY } });
    fake.secrets = { CLOUDFLARE_API_TOKEN: '2026-12-28T09:12:00Z', CLOUDFLARE_ACCOUNT_ID: '2026-12-28T09:14:00Z' };
    const [first, second] = [newRun(Date.now() - DAY), newRun(Date.now() - 600_000)];
    deployed(first);
    failed(second, 'Does Cloudflare accept the secrets?', 'CLOUDFLARE_API_TOKEN', 'Cloudflare refused the token: make a new one.');
    fake.runs = [second, first];
    const other = `1:${'8'.repeat(64)}`;
    await fakeServer(page, { url: DEPLOYED, github: fake, keys: other });
    await page.goto(`${ADMIN}#/server`);
    await signIn(page);
    await expect(state(page, 'deploy')).toHaveText('Failed');
    await expect(step(page, 'deploy')).toContainText('CLOUDFLARE_API_TOKEN: Cloudflare refused the token: make a new one.');
    await expect(step(page, 'deploy')).not.toContainText('exit code');
    await expect(step(page, 'deploy').getByRole('link', { name: 'Open the Run on GitHub' })).toHaveAttribute('href', `https://github.com/owner/jellyfesh/actions/runs/${second.id}`);
    // The server in use has another key than the list says: the apps wouldn't trust it.
    await expect(page.locator('#server-in-use')).toContainText('Answering, with a Problem');
    await expect(page.locator('#server-in-use')).toContainText('is not the one in the list');
    // Deployed again, with the new key in its notice: the list learns it.
    fake.next = (run) => deployed(run, DEPLOYED, other);
    await page.getByRole('button', { name: 'Deploy Again' }).last().click();
    await expect(step(page, 'use')).toContainText('Its key is new');
    await step(page, 'use').getByRole('button', { name: 'Use This Server' }).click();
    await expect(message(page)).toContainText('Published: the list names the server.');
    expect((await published(fake)).server).toEqual({ url: DEPLOYED, keys: other });
    await expect(page.locator('#page-line')).toHaveText('Set up and working');
  });
});

test('the page asks addresses over https only, and runs nothing that isn’t the site’s own', async ({ page }) => {
  await page.goto(ADMIN);
  // A server of the owner's can be at any address, which nobody knows when the site is built (ADR-0058).
  for (const where of ['https://jellyfesh-pro.someone.workers.dev/**', 'https://pro.example.org/**', 'http://plain.example/**']) {
    await page.route(where, (route) => route.fulfill({ status: 200, headers: { 'access-control-allow-origin': '*' }, body: 'reached' }));
  }
  const asked = await page.evaluate(async () => {
    const blocked: string[] = [];
    document.addEventListener('securitypolicyviolation', (event) => blocked.push(`${event.effectiveDirective} ${event.blockedURI && event.blockedURI !== 'inline' ? new URL(event.blockedURI).host : event.blockedURI}`));
    const ask = (url: string) => fetch(url).then((r) => r.text()).catch(() => 'refused');
    const answers = [await ask('https://jellyfesh-pro.someone.workers.dev/v1/status'), await ask('https://pro.example.org/v1/status'), await ask('http://plain.example/')];
    for (const source of ['https://pro.example.org/a.js', null]) {
      const script = document.createElement('script');
      if (source) script.src = source;
      else script.textContent = 'document.title = "run"';
      document.head.append(script);
    }
    // The events come just after the refusals.
    await new Promise((resolve) => setTimeout(resolve, 200));
    return { answers, blocked: blocked.sort(), title: document.title };
  });
  expect(asked).toEqual({ answers: ['reached', 'reached', 'refused'], blocked: ['connect-src plain.example', 'script-src-elem inline', 'script-src-elem pro.example.org'], title: 'Control Panel · Jellyfesh Pro' });
});

test('what a device says about itself is shown as text, never as the page’s own', async ({ page }) => {
  const fake = await fakeGitHub(page);
  const server = await fakeServer(page, { url: DEPLOYED, github: fake });
  const hash = await sample(fake, server, { named: true });
  const model = '<img src=x onerror="document.title=\'owned\'">';
  device(server, hash.ana, { device: '77'.repeat(16), model, os: '<b>bold</b>', ago: 1000 });
  happened(server, hash.ana, { kind: 'sign_in', device: '77'.repeat(16), detail: { platform: 'windows', os: '<b>bold</b>', model, app: '0.1.2' } });
  await page.goto(`${ADMIN}#/sessions`);
  await signIn(page);
  await expect(row(page, model)).toBeVisible();
  await expect(row(page, model)).toContainText('<b>bold</b>');
  await goTo(page, 'Overview');
  await expect(page.locator('#recent')).toContainText(model);
  await expect(page.locator('#page img')).toHaveCount(0);
  await expect(page).toHaveTitle('Overview · Control Panel · Jellyfesh Pro');
});

test.describe('on a phone', () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true });

  test('every page fits, and is reached from the bar at the bottom', async ({ page }) => {
    const fake = await fakeGitHub(page);
    const server = await fakeServer(page, { url: DEPLOYED, github: fake });
    await sample(fake, server, { named: true });
    await page.goto(ADMIN);
    const fits = async () => expect(await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth)).toBe(0);
    await fits();
    await signIn(page);
    const bar = page.getByRole('navigation', { name: 'Pages' });
    for (const name of ['Overview', 'Codes', 'Accounts', 'Sessions', 'Activity', 'Server', 'Settings']) {
      await bar.getByRole('link', { name, exact: true }).tap();
      await expect(heading(page, name)).toBeVisible();
      await page.waitForLoadState('networkidle');
      await fits();
      await everythingIsNamed(page);
      const box = (await bar.boundingBox())!;
      expect(box.y + box.height).toBeLessThanOrEqual(844);
      expect(box.y).toBeGreaterThan(740);
    }
    // A row is a card: everything about a device is there, with its name.
    await bar.getByRole('link', { name: 'Sessions' }).tap();
    const used = row(page, 'Pixel 9').getByRole('cell').filter({ hasText: '5 hours ago' });
    await expect(used).toBeVisible();
    expect(await used.evaluate((cell) => getComputedStyle(cell, '::before').content)).toBe('"Last Use"');
    await bar.getByRole('link', { name: 'Codes' }).tap();
    await expect(heading(page, 'Codes')).toBeVisible();
    await page.getByRole('link', { name: 'Ana Lima' }).tap();
    await expect(heading(page, 'Code for Ana Lima')).toBeVisible();
    await page.waitForLoadState('networkidle');
    await fits();
    await page.getByRole('button', { name: 'Edit Device Limit' }).tap();
    await expect(dialog(page)).toBeInViewport({ ratio: 1 });
  });
});

test('on a tablet and in a small window nothing reaches over its card, and a device stays on its line', async ({ page }) => {
  const fake = await fakeGitHub(page);
  const server = await fakeServer(page, { url: DEPLOYED, github: fake });
  await sampleAccounts(server, await sample(fake, server, { named: true }));
  await page.goto(ADMIN);
  await signIn(page);
  /** The cards something reaches over, and the page itself. */
  const over = () => page.evaluate(() => [document.documentElement, ...document.querySelectorAll('.card')].filter((box) => box.scrollWidth > box.clientWidth).map((box) => box.querySelector('h2, table')?.ariaLabel ?? box.querySelector('h2')?.textContent ?? 'a card'));
  /** On how many lines a text is written. */
  const lines = (text: Locator) =>
    text.evaluate((element) => {
      const range = document.createRange();
      range.selectNodeContents(element);
      return new Set([...range.getClientRects()].map((line) => Math.round(line.bottom))).size;
    });
  const everyWidth = async (name: string) => {
    for (const width of [721, 768, 900, 1024, 1180]) {
      await page.setViewportSize({ width, height: 800 });
      await atRest(page);
      expect(await over(), `${name}, ${width} px wide`).toEqual([]);
      const device = row(page, 'Surface Pro 11');
      if (await device.count()) {
        expect(await lines(device.getByText('Microsoft Surface Pro 11')), `a device on ${name}, ${width} px wide`).toBe(1);
        const state = (await device.getByText('Over the Limit').boundingBox())!;
        const signOut = (await device.getByRole('button', { name: /^Sign Out/ }).boundingBox())!;
        expect(state.x + state.width, `the state beside Sign Out on ${name}, ${width} px wide`).toBeLessThanOrEqual(signOut.x);
      }
    }
  };
  for (const name of ['Overview', 'Codes', 'Accounts', 'Sessions', 'Activity', 'Server', 'Settings']) {
    await goTo(page, name);
    await page.waitForLoadState('networkidle');
    await everyWidth(name);
  }
  // A code with an account: its sessions say which of the two they signed in with.
  await goTo(page, 'Codes');
  await page.getByRole('link', { name: /^Ana Lima/ }).click();
  await expect(heading(page, 'Code for Ana Lima')).toBeVisible();
  await everyWidth('a code’s page');
});

test('with the keyboard and a screen reader: the way past the navigation, dialogs that close with Escape, the focus kept, everything named', async ({ page }) => {
  const fake = await fakeGitHub(page);
  const server = await fakeServer(page, { url: DEPLOYED, github: fake });
  await sample(fake, server, { named: true });
  await page.goto(`${ADMIN}#/codes`);
  await signIn(page);
  await expect(heading(page, 'Codes')).toBeFocused();
  await page.locator('#skip').focus();
  await expect(page.locator('#skip')).toBeInViewport();
  await page.keyboard.press('Enter');
  await expect(page.locator('#page')).toBeFocused();
  await page.keyboard.press('Tab');
  await expect(page.getByRole('button', { name: 'Check a Code' })).toBeFocused();
  await page.keyboard.press('Tab');
  await page.keyboard.press('Enter');
  await expect(dialog(page)).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(dialog(page)).toBeHidden();
  await expect(page.locator('#new-code')).toBeFocused();
  // A filter keeps the focus after it changed the page.
  await page.getByRole('navigation', { name: 'Pages' }).getByRole('link', { name: 'Sessions' }).focus();
  await page.keyboard.press('Enter');
  await expect(heading(page, 'Sessions')).toBeFocused();
  await page.getByRole('button', { name: '30 Days' }).focus();
  await page.keyboard.press('Space');
  await expect(page.getByRole('button', { name: '30 Days' })).toBeFocused();
  await expect(page.getByRole('button', { name: '30 Days' })).toHaveAttribute('aria-pressed', 'true');
  for (const name of ['Overview', 'Codes', 'Accounts', 'Sessions', 'Activity', 'Server', 'Settings']) {
    await goTo(page, name);
    await page.waitForLoadState('networkidle');
    await everythingIsNamed(page);
  }
  await goTo(page, 'Codes');
  await page.getByRole('link', { name: 'Ana Lima' }).click();
  await expect(row(page, 'Pixel 9')).toBeVisible();
  await everythingIsNamed(page);
});
