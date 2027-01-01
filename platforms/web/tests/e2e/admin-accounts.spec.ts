// Accounts in the owner's control panel (website/admin, ADR-0057 §5), served as GitHub Pages serves the
// site, against stand-ins for GitHub and the Pro server (admin-fakes.ts): who may make accounts; a new
// one, whose password is made here, shown once and never sent; one account's page with its Pro, its
// devices, its code and its history; blocking, a new password and deleting; a thousand of them; accounts
// beside codes in Sessions, Activity and the Overview; and a server that has none yet. Every request is
// checked with the owner's public key, and the keys it gets with Node's own PBKDF2.

import { createHash, pbkdf2Sync } from 'node:crypto';
import { expect, type Page, test } from '@playwright/test';
import * as codes from '../../../../website/admin/codes.js';
import { addAccount, ADMIN, blockEverything, DEPLOYED, device, type FakeGitHub, type FakeServer, fakeGitHub, fakeServer, happened, sample, sampleAccounts, signIn, TEST_SECRET } from './admin-fakes';
import { DAY, dialog, everythingIsNamed, goTo, heading, message, row, sayYes } from './admin-page';

/** The key the apps make from a name and a password, made with Node's crypto. */
function keyOf(name: string, password: string) {
  const salt = createHash('sha256').update('jellyfesh pro account salt v1\0').update(name.normalize('NFKC').toLowerCase()).digest();
  return pbkdf2Sync(password.normalize('NFKC'), salt, 600_000, 32, 'sha256').toString('hex');
}

const PASSWORD = /^[2-9cdfhjkmprtwxy]{4}(-[2-9cdfhjkmprtwxy]{4}){3}$/;
const asked = (server: FakeServer, op: string) => server.ops.filter((o) => o.op === op);
const last = (server: FakeServer, op: string) => asked(server, op).at(-1);

let github: FakeGitHub;
let server: FakeServer;
let hash: Awaited<ReturnType<typeof sample>>;
let ids: Awaited<ReturnType<typeof sampleAccounts>>;

/** Opens the panel at `address`, signed in, with the sample codes and accounts. */
async function open(page: Page, address = '#/accounts') {
  await page.goto(`${ADMIN}${address}`);
  await signIn(page);
  await page.waitForLoadState('networkidle');
}

test.beforeEach(async ({ page }) => {
  await blockEverything(page);
  github = await fakeGitHub(page);
  server = await fakeServer(page, { url: DEPLOYED, github });
  hash = await sample(github, server, { named: true });
  ids = await sampleAccounts(server, hash);
});

test('a new account: its password is made here, shown once with the words to send, and never sent', async ({ page, context }) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  const sent: string[] = [];
  page.on('request', (request) => sent.push(`${request.url()} ${request.postData() ?? ''}`));
  await open(page);
  await expect(page.locator('#page-line')).toHaveText('6 accounts: 3 with Pro, 2 waiting for it, 1 blocked');
  await page.getByRole('button', { name: 'New Account…' }).click();
  const make = dialog(page).getByRole('button', { name: 'Make the Account' });
  // A name that can't be one, and one that is there: the dialog says so and keeps what was typed.
  await dialog(page).getByLabel('Name').fill('kei sato');
  await dialog(page).getByLabel('Note').fill('<b>Kei</b>, a friend');
  await make.click();
  await expect(dialog(page).getByRole('alert')).toContainText('This name can’t be used. A name has 3 to 64 letters, numbers and . _ - @ +, without spaces.');
  await dialog(page).getByLabel('Name').fill('ANA.Lima');
  await make.click();
  await expect(dialog(page).getByRole('alert')).toContainText('There is an account with this name already');
  expect(asked(server, 'account_add')).toEqual([]);
  // Until a day, on one device.
  await dialog(page).getByLabel('Name').fill(' Kei.Sato ');
  await dialog(page).getByRole('button', { name: 'Until a Day' }).click();
  await expect(dialog(page).getByRole('button', { name: 'Until a Day' })).toBeFocused();
  await dialog(page).getByLabel('Through').fill('');
  await make.click();
  await expect(dialog(page).getByRole('alert')).toHaveText('Choose the last day Pro works, or For Good.');
  await dialog(page).getByLabel('Through').fill('2099-03-31');
  await dialog(page).getByLabel('Device Limit').fill('1');
  await make.click();

  await expect(dialog(page).getByRole('heading', { name: 'The New Account' })).toBeVisible();
  await expect(page.locator('#login-name')).toHaveText('Kei.Sato');
  const password = (await page.locator('#login-password').textContent())!;
  expect(password).toMatch(PASSWORD);
  // What the server got: the key of that password, and the note sealed for the owner.
  const made = last(server, 'account_add');
  expect(made).toMatchObject({ name: 'Kei.Sato', key: keyOf('Kei.Sato', password), pro: true, pro_until_ms: Date.UTC(2099, 3, 1), devices: 1 });
  expect(made.id).toMatch(/^[0-9a-f]{64}$/);
  const key = await codes.signingKey(TEST_SECRET, 3);
  expect(await codes.openNote(key.noteKey, made.id, made.note)).toBe('<b>Kei</b>, a friend');
  // The words to send, in each language, with the website this page is on.
  const letter = page.locator('#letter-text');
  await expect(letter).toContainText('Settings › Extensions › Jellyfesh Pro and choose Sign In…');
  for (const [language, lang, words] of [
    ['日本語', 'ja', '「設定 › 拡張機能 › Jellyfesh Pro」を開き、「サインイン…」を選びます。'],
    ['简体中文', 'zh-Hans', '打开“设置 › 扩展 › Jellyfesh Pro”，选择“登录…”。'],
    ['繁體中文', 'zh-Hant', '開啟「設定 › 延伸功能 › Jellyfesh Pro」，選擇「登入…」。'],
  ]) {
    await dialog(page).getByRole('button', { name: language }).click();
    await expect(letter).toContainText(words);
    await expect(letter).toHaveAttribute('lang', lang);
  }
  await dialog(page).getByRole('button', { name: 'Copy the Words to Send' }).click();
  await expect(dialog(page).getByRole('button', { name: 'Copied' })).toBeVisible();
  const copied = await page.evaluate(() => navigator.clipboard.readText());
  expect(copied).toContain(`帳號名稱：Kei.Sato\n密碼：${password}\n`);
  expect(copied).toContain(`${new URL('../download.html', ADMIN).href}\n`);
  await page.keyboard.press('Escape');
  await expect(dialog(page)).toBeHidden();
  await expect(message(page)).toContainText('“Kei.Sato” can sign in now.');

  // The password went nowhere, and nothing of it stays.
  for (const request of sent) expect(request).not.toContain(password);
  // (The dialog fades away for a moment after it has closed.)
  await expect.poll(() => page.evaluate(() => document.documentElement.outerHTML + JSON.stringify({ ...localStorage }) + JSON.stringify({ ...sessionStorage }))).not.toContain(password);
  const kei = row(page, 'Kei.Sato');
  await expect(kei).toContainText('On until 31 Mar 2099');
  await expect(kei).toContainText('0 of 1');
  await expect(kei).toContainText('Not used yet');
  await expect(kei).toContainText('<b>Kei</b>, a friend');
  await expect(page.locator('#page-line')).toHaveText('7 accounts: 4 with Pro, 2 waiting for it, 1 blocked');
  // The same name once more, for which the server has the last word.
  addAccount(server, { id: 'f'.repeat(64), name: 'late' });
  await page.getByRole('button', { name: 'New Account…' }).click();
  await dialog(page).getByLabel('Name').fill('Late');
  await dialog(page).getByRole('button', { name: 'Off' }).click();
  await make.click();
  await expect(dialog(page).getByRole('alert')).toContainText('There is an account with this name already');
  expect(last(server, 'account_add')).toMatchObject({ pro: false, pro_until_ms: null, devices: 3, note: null });
});

test('who may make accounts is saved at once, with the pointer and with the keyboard', async ({ page }) => {
  await open(page);
  const ways = page.getByRole('radiogroup', { name: 'People Can Make Accounts' });
  await expect(ways.getByRole('radio', { name: 'With a Code' })).toBeChecked();
  await expect(ways).toContainText('You make every account here, and send its name and password.');
  await ways.getByRole('radio', { name: 'Anyone' }).click();
  await expect(message(page)).toContainText('Saved: anyone can make an account. You turn Pro on for it.');
  expect(server.sign_up).toBe('open');
  await expect(ways.getByRole('radio', { name: 'Anyone' })).toBeChecked();
  // On with the arrow keys, which go through them one by one: what it stops at counts.
  await ways.getByRole('radio', { name: 'Anyone' }).focus();
  await page.keyboard.press('ArrowDown');
  await expect.poll(() => server.sign_up).toBe('off');
  await expect(ways.getByRole('radio', { name: 'Only Me' })).toBeChecked();
  await expect(ways.getByRole('radio', { name: 'Only Me' })).toBeFocused();
  // Not saved: it goes back to what the server says.
  server.fail = 503;
  await ways.getByRole('radio', { name: 'With a Code' }).click();
  await expect(message(page)).toContainText('The Pro server answered 503 (down).');
  server.fail = null;
  await expect(ways.getByRole('radio', { name: 'Only Me' })).toBeChecked();
  expect(server.sign_up).toBe('off');
});

test('one account: Pro with one click or until a day, its limit and its note, each at once', async ({ page }) => {
  await open(page);
  await page.getByRole('link', { name: 'lee_88' }).click();
  await expect(heading(page, 'lee_88')).toBeVisible();
  await expect(page).toHaveURL(new RegExp(`#/accounts/${ids.lee}$`));
  const details = page.locator('#details');
  const gives = page.getByRole('switch', { name: 'Give It Jellyfesh Pro' });
  await expect(gives).not.toBeChecked();
  await expect(details).toContainText('It has no Pro. Turn this on to give it Pro for good, or choose its last day below.');
  await expect(details).toContainText('1 of 3');
  await expect(details).toContainText('The person’s own');
  await expect(details).toContainText('in the app');
  await expect(row(page, 'Chrome 149')).toContainText('Singapore');
  // One click gives it Pro, one takes it away.
  await gives.check();
  await expect(message(page)).toContainText('Pro is on for “lee_88”. A device that is signed in gets it when Jellyfesh starts next, or with Check Again.');
  expect(last(server, 'account_set')).toMatchObject({ id: ids.lee, pro: true, pro_until_ms: null });
  await expect(gives).toBeChecked();
  await expect(page.locator('#page-line')).toContainText('On');
  await expect(details).toContainText('You gave it Pro for good.');
  await expect(page.locator('#history')).toContainText('Pro turned on');
  await gives.uncheck();
  await expect(message(page)).toContainText('Pro is off for “lee_88”: its devices lose it at their next check.');
  await expect(page.locator('#page-line')).toContainText('Off');
  // Until a day, which turns it on too; then for good again.
  await page.getByRole('button', { name: 'Edit the Day Pro Ends' }).click();
  await dialog(page).getByLabel('Through').fill('2099-06-30');
  await dialog(page).getByRole('button', { name: 'Save' }).click();
  await expect(message(page)).toContainText('Pro is on for “lee_88” through 30 Jun 2099.');
  expect(last(server, 'account_set')).toMatchObject({ pro: true, pro_until_ms: Date.UTC(2099, 6, 1) });
  await expect(page.locator('#page-line')).toContainText('On until 30 Jun 2099');
  await expect(page.getByRole('button', { name: 'Edit the Day Pro Ends' })).toBeFocused();
  // A day that is over is no gift.
  await page.getByRole('button', { name: 'Edit the Day Pro Ends' }).click();
  await expect(dialog(page).getByLabel('Through')).toHaveValue('2099-06-30');
  await dialog(page).getByLabel('Through').fill('2020-01-01');
  await dialog(page).getByRole('button', { name: 'Save' }).click();
  await expect(dialog(page).getByRole('alert')).toContainText('That day is over');
  await dialog(page).getByLabel('Through').fill('');
  await dialog(page).getByRole('button', { name: 'Save' }).click();
  await expect(page.locator('#history')).toContainText('Pro’s end changed: 30 Jun 2099 → none');
  // Its limit and its note.
  await page.getByRole('button', { name: 'Edit Device Limit' }).click();
  await dialog(page).getByLabel('Device Limit').fill('5');
  await dialog(page).getByRole('button', { name: 'Save Limit' }).click();
  await expect(message(page)).toContainText('“lee_88” may be signed in on 5 devices.');
  await expect(details).toContainText('1 of 5');
  await page.getByRole('button', { name: 'Edit Note' }).click();
  await dialog(page).getByLabel('Note').fill('Lee from Singapore');
  await dialog(page).getByRole('button', { name: 'Save Note' }).click();
  await expect(details).toContainText('Lee from Singapore');
  const key = await codes.signingKey(TEST_SECRET, 3);
  expect(await codes.openNote(key.noteKey, ids.lee, server.accounts.get(ids.lee)!.note)).toBe('Lee from Singapore');
  // As it was: nothing is asked.
  const before = asked(server, 'account_set').length;
  await page.getByRole('button', { name: 'Edit Note' }).click();
  await dialog(page).getByRole('button', { name: 'Save Note' }).click();
  await expect(message(page)).toContainText('The note is as it was.');
  expect(asked(server, 'account_set')).toHaveLength(before);
  // A failure is said, and the switch goes back.
  server.fail = 503;
  await gives.uncheck();
  await expect(message(page)).toContainText('The Pro server answered 503 (down).');
  await expect(gives).toBeChecked();
  server.fail = null;
  // Back in the list, the row says it too.
  await page.getByRole('link', { name: 'Accounts', exact: true }).last().click();
  await expect(row(page, 'lee_88')).toContainText('Lee from Singapore');
});

test('one account: its devices are signed out, it gets a new password, is blocked and allowed, and deleted', async ({ page }) => {
  await open(page, `#/accounts/${ids.mio}`);
  await expect(heading(page, 'mio@example.com')).toBeVisible();
  await expect(row(page, 'Mac16,10')).toContainText('macOS 26.1, Jellyfesh 0.2.0');
  await expect(row(page, 'Mac16,10')).toContainText('Kyoto, Japan');
  await expect(row(page, 'Mac16,10')).toContainText('198.51.100.12');
  await expect(page.locator('#uses')).toContainText('Each time an app starts and checks the account.');
  const history = page.locator('#history');
  await expect(history).toContainText('Password changed by the person');
  await expect(history).toContainText('Account made by you');
  // One device, and then how many are left.
  await page.getByRole('button', { name: /^Sign Out Google Pixel 10/ }).click();
  await expect(dialog(page)).toContainText('Signing in there again with the name and the password signs it back in while there is room.');
  await sayYes(page, 'Sign Out');
  await expect(message(page)).toContainText('Signed out: Google Pixel 10 loses Pro at its next check.');
  expect(last(server, 'sign_out')).toMatchObject({ hash: ids.mio, device: 'd2'.repeat(16) });
  await expect(page.locator('#details')).toContainText('1 of 3');
  // A new password, with its devices signed out.
  await page.getByRole('button', { name: 'New Password…' }).click();
  await dialog(page).getByLabel('Sign Out Its Devices').check();
  await dialog(page).getByRole('button', { name: 'Make a New Password' }).click();
  await expect(dialog(page).getByRole('heading', { name: 'The New Password' })).toBeVisible();
  const password = (await page.locator('#login-password').textContent())!;
  expect(last(server, 'account_password')).toMatchObject({ id: ids.mio, key: keyOf('mio@example.com', password), sign_out: true });
  await expect(page.locator('#letter-text')).toContainText('Your Jellyfesh Pro account has a new password.');
  await dialog(page).getByRole('button', { name: 'Done' }).click();
  await expect(message(page)).toContainText('“mio@example.com” has a new password; the old one works no more. One device is signed out.');
  await expect(page.locator('#page-line')).toContainText('First password');
  await expect(row(page, 'Mac16,10')).toContainText('Signed Out');
  await expect(history).toContainText('New password made by you');
  // Blocked: it asks first, and says what that does.
  device(server, ids.mio, { device: 'e1'.repeat(16), model: 'Mac17,1' });
  await page.getByRole('button', { name: 'Reload' }).click();
  await expect(row(page, 'Mac17,1')).toBeVisible();
  await page.getByRole('button', { name: 'Block Sign-In' }).click();
  await expect(dialog(page)).toContainText('Nobody can sign in to the account until you allow it again. It signs its device out, which loses Pro at the next check.');
  await sayYes(page, 'Block Sign-In');
  await expect(message(page)).toContainText('Nobody can sign in to “mio@example.com” until you allow it again. One device is signed out.');
  await expect(page.locator('#page-line')).toContainText('Sign-In Blocked');
  await page.getByRole('button', { name: 'Allow Sign-In' }).click();
  await expect(message(page)).toContainText('“mio@example.com” can sign in again.');
  await expect(page.locator('#page-line')).not.toContainText('Blocked');
  await expect(history).toContainText('Sign-in allowed again');
  // Deleted, after it said what goes.
  await page.getByRole('button', { name: 'Delete Account…' }).click();
  await expect(dialog(page)).toContainText('Its name, password, note, devices and history are deleted from the Pro server, and its Pro ends.');
  await dialog(page).getByRole('button', { name: 'Cancel' }).click();
  expect(server.accounts.has(ids.mio)).toBe(true);
  await page.getByRole('button', { name: 'Delete Account…' }).click();
  await sayYes(page, 'Delete Account');
  await expect(heading(page, 'Accounts')).toBeVisible();
  await expect(message(page)).toContainText('The account “mio@example.com” is deleted.');
  expect(server.accounts.has(ids.mio)).toBe(false);
  await expect(row(page, 'mio@example.com')).toBeHidden();
  // Its address is there still, and says so.
  await page.goto(`${ADMIN}#/accounts/${ids.mio}`);
  await expect(page.getByRole('heading', { name: 'This Account Is Not There' })).toBeVisible();
  // One that its person deleted while its page was open.
  await page.goto(`${ADMIN}#/accounts/${ids.taro}`);
  await expect(heading(page, '山田太郎')).toBeVisible();
  server.accounts.delete(ids.taro);
  await page.getByRole('switch', { name: 'Give It Jellyfesh Pro' }).uncheck();
  await expect(message(page)).toContainText('The Pro server has no such account any more');
});

test('a code and the account it is joined to lead to each other, and share their devices’ limit', async ({ page }) => {
  await open(page, `#/accounts/${ids.ana}`);
  await expect(page.locator('#page-line')).toContainText('From a Code');
  const details = page.locator('#details');
  await expect(details).toContainText('It has Pro from its code.');
  // Its own device and the three of the code: one more than the code allows, the last that signed in.
  await expect(details).toContainText('4 of 3');
  await expect(details).toContainText('3 devices, as its code');
  await expect(page.getByRole('button', { name: 'Edit Device Limit' })).toBeDisabled();
  await expect(row(page, 'Surface Pro 11')).toContainText('Over the Limit');
  await expect(row(page, 'Google Pixel 9')).toContainText('Code Ana Lima');
  // Blocking the account leaves the code to whoever has it: the question says so, and leads there.
  await page.getByRole('button', { name: 'Block Sign-In' }).click();
  await expect(dialog(page)).toContainText('Its code …-0CBND goes on working. To end that too, remove the code.');
  await dialog(page).getByRole('link', { name: 'Open the Code' }).click();
  await expect(heading(page, 'Code for Ana Lima')).toBeVisible();
  expect(asked(server, 'account_set')).toEqual([]);
  await page.goBack();
  await expect(heading(page, 'ana.lima')).toBeVisible();
  await details.getByRole('link', { name: 'Ana Lima' }).click();
  await expect(heading(page, 'Code for Ana Lima')).toBeVisible();
  await expect(page.locator('#details')).toContainText('4 of 3');
  await expect(row(page, 'Surface Pro 11')).toContainText('Account ana.lima');
  // Without the code it has no Pro; the question says so.
  await page.getByRole('button', { name: 'Remove Code…' }).click();
  await expect(dialog(page)).toContainText('The account “ana.lima” loses the Pro it has from this code.');
  await sayYes(page, 'Remove Code');
  await expect(message(page)).toContainText('Published: the code is removed.');
  await page.locator('#details').getByRole('link', { name: 'ana.lima' }).click();
  await expect(heading(page, 'ana.lima')).toBeVisible();
  await expect(page.locator('#page-line')).toContainText('Off');
  await expect(page.locator('#details')).toContainText('Its code works no more, so it has no Pro.');
  // Given by the owner it has Pro whatever becomes of the code.
  await page.getByRole('switch', { name: 'Give It Jellyfesh Pro' }).check();
  await expect(page.locator('#page-line')).toContainText('On');
  await expect(page.getByRole('button', { name: 'Edit Device Limit' })).toBeEnabled();
  // Codes names the account of a code, too.
  await goTo(page, 'Codes');
  await expect(row(page, 'Ana Lima')).toContainText('ana.lima');
});

test('a thousand accounts are searched, filtered and sorted without a wait', async ({ page }) => {
  const key = await codes.signingKey(TEST_SECRET, 3);
  const now = Date.now();
  for (let i = 0; i < 1000; i++) {
    const id = (0x10000 + i).toString(16).padStart(64, '0');
    addAccount(server, { id, name: `person-${i}`, pro: i % 4 === 0, blocked: i % 100 === 7, last_ms: now - (i % 60) * DAY, ago: 61 * DAY + i * 60_000, note: i % 10 === 0 ? await codes.sealNote(key.noteKey, id, `Note ${i}`) : null });
  }
  await open(page);
  const rows = page.locator('#accounts-results').getByRole('row');
  const names = () => page.locator('#accounts-results .over-row .one').allTextContents();
  await expect(page.locator('#page-line')).toContainText('1,006 accounts');
  await expect(rows).toHaveCount(51);
  await page.getByRole('button', { name: 'Show More' }).click();
  await expect(rows).toHaveCount(101);
  // By name and note; the field keeps the focus while it is typed in.
  const search = page.getByRole('searchbox', { name: 'Search Accounts' });
  await search.pressSequentially('PERSON-99');
  await expect(search).toBeFocused();
  await expect(rows).toHaveCount(12);
  await search.fill('note 990');
  await expect(rows).toHaveCount(2);
  await expect(row(page, 'person-990')).toContainText('Note 990');
  await search.fill('nobody like this');
  await page.getByRole('button', { name: 'Show All Accounts' }).click();
  await expect(search).toHaveValue('');
  // Each filter says how many it has.
  const show = page.getByRole('group', { name: 'Show', exact: true });
  await expect(show.getByRole('button', { name: /^Blocked/ })).toHaveText('Blocked 11');
  await show.getByRole('button', { name: /^Blocked/ }).click();
  await expect(rows).toHaveCount(12);
  await expect(show.getByRole('button', { name: /^Blocked/ })).toBeFocused();
  await show.getByRole('button', { name: /^Waits for Pro/ }).click();
  await expect(row(page, 'lee_88')).toBeVisible();
  // Half of them were last used over 30 days ago, and so were Zoé and rui.
  const unused = Array.from({ length: 1000 }, (_, i) => i % 60).filter((days) => days >= 30).length + 2;
  await expect(show.getByRole('button', { name: /^Not Used for 30 Days/ })).toHaveText(`Not Used for 30 Days ${unused}`);
  await show.getByRole('button', { name: /^Has Pro/ }).click();
  await show.getByRole('button', { name: /^All/ }).click();
  // Sorted each way, the numbers in a name as numbers.
  const sort = page.getByRole('combobox', { name: 'Sort' });
  await sort.selectOption({ label: 'Name' });
  expect((await names()).slice(0, 6)).toEqual(['ana.lima', 'lee_88', 'mio@example.com', 'person-0', 'person-1', 'person-2']);
  await sort.selectOption({ label: 'Most Devices First' });
  expect((await names())[0]).toBe('ana.lima');
  await sort.selectOption({ label: 'Without Pro First' });
  await expect(rows.nth(1)).toContainText('Off');
  await sort.selectOption({ label: 'Last Used First' });
  expect((await names()).slice(0, 2)).toEqual(['person-0', 'person-60']);
  await sort.selectOption({ label: 'Newest First' });
  expect((await names())[0]).toBe('lee_88');
  // How long the page is at work when a letter is typed: well within what anyone notices.
  const took = await search.evaluate(async (field: HTMLInputElement) => {
    const times: number[] = [];
    for (const text of ['p', 'pe', 'per', 'pers', 'perso', 'person', 'person-', 'person-5']) {
      field.value = text;
      const from = performance.now();
      field.dispatchEvent(new Event('input', { bubbles: true }));
      void document.body.offsetHeight;
      times.push(performance.now() - from);
    }
    return times.sort((a, b) => a - b)[4];
  });
  expect(took).toBeLessThan(150);
});

test('Sessions, Activity and the Overview name accounts beside codes', async ({ page }) => {
  await open(page, '#/overview');
  const tile = (name: string) => page.locator('.tile').filter({ hasText: name });
  await expect(tile('Accounts').locator('.tile-value').first()).toHaveText('6');
  await expect(tile('Accounts').first()).toContainText('3 with Pro, 2 waiting');
  await expect(tile('Signed-In Devices').locator('.tile-value')).toHaveText('14');
  await expect(page.locator('#recent')).toContainText('Account made in the app');
  await expect(page.locator('#recent').getByRole('link', { name: 'lee_88' }).first()).toHaveAttribute('href', `#/accounts/${ids.lee}`);
  const look = page.locator('#look');
  await expect(look).toContainText('The account ana.lima: signed in on 4 devices, but its limit is 3.');
  await expect(look).toContainText('The account 山田太郎: has Pro through');
  // The accounts that wait for Pro, listed.
  await look.getByRole('link', { name: /^2 accounts wait for Pro/ }).click();
  await expect(heading(page, 'Accounts')).toBeVisible();
  await expect(page.locator('#accounts-results').getByRole('row')).toHaveCount(3);
  await expect(page.getByRole('button', { name: /^Waits for Pro/ })).toHaveAttribute('aria-pressed', 'true');

  // Sessions: by name, by kind, and of one account.
  await goTo(page, 'Sessions');
  const line = page.locator('#sessions-line');
  await expect(line).toHaveText('17 sessions: 14 signed in, 3 not');
  await page.getByRole('searchbox', { name: 'Search Sessions' }).fill('mio');
  await expect(line).toHaveText('2 sessions: 2 signed in, 0 not');
  await page.getByRole('button', { name: 'Clear Filters' }).click();
  const whose = page.getByRole('combobox', { name: 'Code or Account' });
  await whose.selectOption({ label: 'Every Account' });
  await expect(line).toHaveText('5 sessions: 4 signed in, 1 not');
  await whose.selectOption({ label: 'Every Code' });
  await expect(line).toHaveText('12 sessions: 10 signed in, 2 not');
  await whose.selectOption({ label: 'lee_88' });
  await expect(line).toHaveText('1 session: 1 signed in, 0 not');
  await page.locator('#sessions-results').getByRole('link', { name: 'lee_88' }).click();
  await expect(heading(page, 'lee_88')).toBeVisible();

  // Activity of one account.
  await goTo(page, 'Activity');
  await page.getByRole('combobox', { name: 'Code or Account' }).selectOption({ label: 'mio@example.com' });
  const uses = server.daily.filter((d) => d.hash === ids.mio).reduce((n, d) => n + d.uses, 0);
  await expect(page.locator('#uses')).toContainText(`${uses} uses on`);
  expect(last(server, 'activity')).toMatchObject({ hash: ids.mio });
  await expect(page.locator('#history').getByRole('listitem')).toHaveCount(5);
  await expect(page.locator('#history')).not.toContainText('Code added');
  // What a person did on another device isn't the owner's doing.
  happened(server, ids.mio, { kind: 'sign_out', device: 'd2'.repeat(16), detail: { platform: 'android', os: 'Android 16', model: 'Google Pixel 10', app: '0.2.0', by: 'person' } });
  await page.getByRole('button', { name: 'Reload' }).click();
  await expect(page.locator('#history')).toContainText('Signed out from another device');
});

test('a server from before accounts says so on Accounts, and the other pages go on without', async ({ page }) => {
  server.accounts.clear();
  for (const id of Object.values(ids)) {
    server.devices.delete(id);
    server.events.delete(id);
  }
  server.old = true;
  await open(page);
  await expect(page.getByText('This Pro server can’t do this yet.')).toBeVisible();
  await expect(page.getByText('The Pro server is from an earlier version and can’t answer this. Deploy it again (the Server page).')).toBeVisible();
  await expect(page.getByRole('button', { name: 'New Account…' })).toBeHidden();
  await expect(page.getByRole('link', { name: 'Pro server: answering' })).toBeVisible();
  await goTo(page, 'Overview');
  await expect(page.locator('.tile')).toHaveCount(4);
  await expect(page.getByRole('button', { name: 'New Account…' })).toBeHidden();
  await goTo(page, 'Sessions');
  await expect(page.locator('#sessions-line')).toHaveText('12 sessions: 10 signed in, 2 not');
  await expect(page.getByRole('combobox', { name: 'Code', exact: true })).toBeVisible();
  await goTo(page, 'Accounts');
  await page.getByRole('link', { name: 'Open the Server Page' }).click();
  await expect(page.locator('#server-in-use')).toContainText('It is from an earlier version');
  // Deployed again: the accounts are there.
  server.old = false;
  await goTo(page, 'Accounts');
  await expect(page.getByRole('heading', { name: 'No Accounts Yet' })).toBeVisible();
  await page.locator('#first-account').click();
  await expect(dialog(page).getByRole('heading', { name: 'New Account' })).toBeVisible();
});

test('without a server Accounts says what the server would add, and the way to it', async ({ page }) => {
  await page.unrouteAll();
  await blockEverything(page);
  await sample(await fakeGitHub(page), null);
  await open(page);
  await expect(page.getByRole('heading', { name: 'No Pro Server Yet' })).toBeVisible();
  await expect(page.getByText('People sign in to Jellyfesh Pro with a name and a password instead of entering a code')).toBeVisible();
  await page.getByRole('link', { name: 'Set Up the Pro Server' }).click();
  await expect(heading(page, 'Server')).toBeVisible();
});

test.describe('accounts on a phone', () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true });

  test('the list, one account and both dialogs fit, and everything has a name', async ({ page }) => {
    await open(page);
    const fits = async () => expect(await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth)).toBe(0);
    await fits();
    await everythingIsNamed(page);
    // The filters are a menu here.
    await expect(page.getByRole('group', { name: 'Show', exact: true })).toBeHidden();
    await page.getByRole('combobox', { name: 'Show' }).selectOption({ label: 'Has Pro (3)' });
    await expect(page.locator('#accounts-results').getByRole('row')).toHaveCount(4);
    const used = row(page, 'mio@example.com').getByRole('cell').filter({ hasText: '7 minutes ago' });
    expect(await used.evaluate((cell) => getComputedStyle(cell, '::before').content)).toBe('"Last Use"');
    await page.getByRole('button', { name: 'New Account…' }).tap();
    await dialog(page).getByLabel('Name').fill('kei');
    await dialog(page).getByRole('button', { name: 'Until a Day' }).tap();
    await expect(dialog(page)).toBeInViewport({ ratio: 1 });
    await dialog(page).getByRole('button', { name: 'Make the Account' }).tap();
    await expect(page.locator('#login-password')).toHaveText(PASSWORD);
    await expect(dialog(page)).toBeInViewport({ ratio: 1 });
    await everythingIsNamed(page);
    await dialog(page).getByRole('link', { name: 'Open Its Page' }).tap();
    await expect(heading(page, 'kei')).toBeVisible();
    await page.waitForLoadState('networkidle');
    await fits();
    await everythingIsNamed(page);
  });
});
