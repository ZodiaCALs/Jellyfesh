// The owner's controller for Pro codes (website/admin, ADR-0032 §4), served as GitHub Pages serves
// the site (tests/mock/site.mjs), against a mocked GitHub API: sign in with a token and the TEST
// signing key ([7; 32], key id 3, never a release key), make the branch with the first code, add,
// check and remove codes, turn the switch, and each failure in the owner's words. Every list it
// publishes is checked with the controller's own code, as the apps check it.

import { expect, type Page, type Route, test } from '@playwright/test';
import * as codes from '../../../../website/admin/codes.js';

const ADMIN = 'http://127.0.0.1:4660/admin/';
const TEST_SECRET = '07'.repeat(32);
const TEST_KEYS = codes.parsePublicKeys('3:ea4a6c63e29c520abef5507b132ec5f9954776aebebe7b92421eea691446d22c')!;
const API = 'https://api.github.com/repos/owner/jellyfesh';

/** The repository as the fake GitHub holds it: the list's text and blob sha, and what was asked. */
interface Fake {
  file: { text: string; sha: string } | null;
  calls: { method: string; path: string; body: any; auth: string | undefined }[];
  /** Answer the next call with this status instead (once). */
  fail: { status: number; message: string } | null;
  branchCommits: { message: string; parents: string[] }[];
}

let shas = 0;

async function fakeGitHub(page: Page): Promise<Fake> {
  const fake: Fake = { file: null, calls: [], fail: null, branchCommits: [] };
  const blobs = new Map<string, string>();
  await page.route('https://api.github.com/**', async (route: Route) => {
    const request = route.request();
    const url = new URL(request.url());
    const body = request.postData() ? JSON.parse(request.postData()!) : null;
    fake.calls.push({ method: request.method(), path: url.pathname + url.search, body, auth: request.headers().authorization });
    const json = (status: number, value: unknown) =>
      route.fulfill({ status, contentType: 'application/json', headers: { 'access-control-allow-origin': '*' }, body: JSON.stringify(value) });
    if (fake.fail) {
      const { status, message } = fake.fail;
      fake.fail = null;
      return json(status, { message });
    }
    const path = url.pathname;
    if (request.method() === 'GET' && path === '/repos/owner/jellyfesh') return json(200, { full_name: 'owner/jellyfesh' });
    if (path === '/repos/owner/jellyfesh/contents/pro-codes.json') {
      if (request.method() === 'GET') {
        if (!fake.file || url.searchParams.get('ref') !== 'pro-codes') return json(404, { message: 'Not Found' });
        return json(200, { type: 'file', encoding: 'base64', sha: fake.file.sha, content: Buffer.from(fake.file.text).toString('base64') });
      }
      if (request.method() === 'PUT') {
        if (!fake.file || body.sha !== fake.file.sha) return json(409, { message: `pro-codes.json does not match ${body.sha}` });
        fake.file = { text: Buffer.from(body.content, 'base64').toString('utf8'), sha: `sha${++shas}` };
        return json(200, { content: { sha: fake.file.sha } });
      }
    }
    if (request.method() === 'POST' && path === '/repos/owner/jellyfesh/git/blobs') {
      const sha = `blob${++shas}`;
      blobs.set(sha, Buffer.from(body.content, 'base64').toString('utf8'));
      return json(201, { sha });
    }
    if (request.method() === 'POST' && path === '/repos/owner/jellyfesh/git/trees') return json(201, { sha: `tree${++shas}`, tree: body.tree });
    if (request.method() === 'POST' && path === '/repos/owner/jellyfesh/git/commits') {
      fake.branchCommits.push({ message: body.message, parents: body.parents });
      return json(201, { sha: `commit${++shas}` });
    }
    if (request.method() === 'POST' && path === '/repos/owner/jellyfesh/git/refs') {
      const blob = fake.calls.find((c) => c.path.endsWith('/git/trees'))!.body.tree[0].sha;
      fake.file = { text: blobs.get(blob)!, sha: blob };
      return json(201, { ref: body.ref });
    }
    return json(404, { message: 'Not Found' });
  });
  return fake;
}

async function signIn(page: Page, { token = 'github_pat_test', secret = TEST_SECRET, remember = false } = {}) {
  await page.getByLabel('GitHub Token').fill(token);
  await page.getByLabel('Signing Key').fill(secret);
  if (remember) await page.getByLabel('Remember the token on this device').check();
  await page.getByRole('button', { name: 'Open' }).click();
}

/** The list the fake GitHub holds, checked as the apps check it. */
async function published(fake: Fake) {
  const checked = await codes.verifyList(fake.file!.text, TEST_KEYS);
  expect(checked.error).toBeUndefined();
  return checked.list!;
}

test('the controller is hidden from search engines and says what it needs', async ({ page }) => {
  await page.goto(ADMIN);
  await expect(page).toHaveTitle('Pro Codes · Jellyfesh');
  await expect(page.locator('meta[name="robots"]')).toHaveAttribute('content', 'noindex, nofollow');
  await expect(page.getByLabel('Repository')).toHaveValue('owner/jellyfesh');
  await expect(page.getByText('Contents: Read and write on this repository only')).toBeVisible();
});

test('the first code makes the branch, and codes are added, checked and removed', async ({ page }) => {
  const fake = await fakeGitHub(page);
  await page.goto(ADMIN);
  await signIn(page);
  await expect(page.getByRole('heading', { name: 'Codes', exact: true })).toBeVisible();
  await expect(page.getByText('No list yet: adding the first code makes it.')).toBeVisible();
  await expect(page.getByRole('switch', { name: 'Check codes at every launch' })).toBeChecked();

  // The first code, with a note only the owner can read.
  await page.getByLabel('Note').fill('Kim, Kickstarter backer');
  await page.getByRole('button', { name: 'Add Code' }).click();
  const shown = page.locator('#new-code-text');
  await expect(shown).toHaveText(/^[0-9A-HJKMNP-TV-Z]{5}(-[0-9A-HJKMNP-TV-Z]{5}){3}$/);
  const first = (await shown.textContent())!;
  await expect(page.getByText('Copy it now: it isn’t shown again.')).toBeVisible();
  // A branch of its own: a commit with no parent, then the ref.
  expect(fake.branchCommits).toEqual([{ message: 'Pro codes: one added', parents: [] }]);
  expect(fake.calls.map((c) => `${c.method} ${c.path.split('?')[0].replace(API, '')}`)).toContain('POST /repos/owner/jellyfesh/git/refs');
  let list = await published(fake);
  expect(list.version).toBe(1);
  expect(list.check_at_launch).toBe(true);
  expect(list.codes.map((c: { hash: string }) => c.hash)).toEqual([await codes.hashCode(codes.normalise(first)!)]);
  // Neither the code nor the note is in the list or the commit, and the token went only to GitHub.
  expect(fake.file!.text).not.toContain(first.replace(/-/g, ''));
  expect(fake.file!.text).not.toContain('Kim');
  expect(fake.calls.every((c) => c.auth === 'Bearer github_pat_test')).toBe(true);
  const row = page.getByRole('row').filter({ hasText: 'Kim, Kickstarter backer' });
  await expect(row).toBeVisible();
  await expect(page.getByText(/^1 code · list version 1/)).toBeVisible();

  // A second code, published over the first list with its sha.
  await page.getByRole('button', { name: 'Add Code' }).click();
  await expect(shown).not.toHaveText(first);
  const second = (await shown.textContent())!;
  list = await published(fake);
  expect(list.version).toBe(2);
  expect(list.codes).toHaveLength(2);
  expect(fake.calls.filter((c) => c.method === 'PUT').at(-1)!.body.branch).toBe('pro-codes');

  // Check a Code: listed, not listed, not a code.
  await page.getByLabel('Code', { exact: true }).fill(first.toLowerCase().replace(/-/g, ' '));
  await page.getByRole('button', { name: 'Check', exact: true }).click();
  await expect(page.locator('#check-result')).toHaveText(new RegExp(`^${first} is listed: added .+, for Kim, Kickstarter backer\\.$`));
  await page.getByLabel('Code', { exact: true }).fill('ZZZZZ-YYYYY-XXXXX-WWWWW');
  await page.getByRole('button', { name: 'Check', exact: true }).click();
  await expect(page.locator('#check-result')).toHaveText('ZZZZZ-YYYYY-XXXXX-WWWWW is not listed.');
  await page.getByLabel('Code', { exact: true }).fill('JFP1-NOPE');
  await page.getByRole('button', { name: 'Check', exact: true }).click();
  await expect(page.locator('#check-result')).toHaveText('That doesn’t look like a Jellyfesh code.');

  // The switch off: a new list says so.
  await page.getByRole('switch', { name: 'Check codes at every launch' }).uncheck();
  await expect(page.getByText('Published: apps stop checking codes and keep their last answer.')).toBeVisible();
  expect((await published(fake)).check_at_launch).toBe(false);

  // Remove the first code: it asks first.
  page.once('dialog', (dialog) => void dialog.accept());
  await row.getByRole('button', { name: /^Remove the code added/ }).click();
  await expect(page.getByText('Published: the code is no longer listed.', { exact: false })).toBeVisible();
  list = await published(fake);
  expect(list.codes.map((c: { hash: string }) => c.hash)).toEqual([await codes.hashCode(codes.normalise(second)!)]);
  expect(list.check_at_launch).toBe(false);
  await expect(page.getByText(/^1 code · list version 4/)).toBeVisible();
});

test('a list made earlier opens with its notes; another key’s list is refused', async ({ page }) => {
  const fake = await fakeGitHub(page);
  const key = await codes.signingKey(TEST_SECRET, 3);
  const hash = await codes.hashCode(codes.normalise('7K3QF-9XH2M-R4TWZ-0CBND')!);
  const entry = { hash, added: '2026-12-05', note: await codes.sealNote(key.noteKey, hash, 'Sato') };
  fake.file = { text: await codes.signList(codes.payloadText({ version: 9, updated_ms: Date.UTC(2026, 11, 5), check_at_launch: true, codes: [entry] }), key), sha: 'old' };
  await page.goto(ADMIN);
  await signIn(page);
  await expect(page.getByText(/^1 code · list version 9/)).toBeVisible();
  await expect(page.getByRole('cell', { name: 'Sato', exact: true })).toBeVisible();
  // A conflict: the list changed on GitHub meanwhile.
  fake.file.sha = 'changed-elsewhere';
  await page.getByRole('button', { name: 'Add Code' }).click();
  await expect(page.getByRole('alert')).toHaveText(/^The list changed on GitHub since this page read it\. Reload, then try again/);
  await page.getByRole('button', { name: 'Reload' }).click();
  await page.getByRole('button', { name: 'Add Code' }).click();
  await expect(page.getByText(/^2 codes · list version 10/)).toBeVisible();

  // A list signed by a key the site doesn't know can't be changed here.
  const stranger = await codes.signingKey('09'.repeat(32), 3);
  fake.file = { text: await codes.signList(codes.payloadText({ version: 1, updated_ms: 1, check_at_launch: true, codes: [] }), stranger), sha: 's' };
  await page.goto(ADMIN);
  await signIn(page);
  await expect(page.getByRole('alert')).toHaveText(/has a signature that doesn’t match, so it can’t be changed from here/);
  await expect(page.getByRole('heading', { name: 'Codes', exact: true })).toBeHidden();
});

test('a bad token, a key the apps don’t know and a token kept for the session', async ({ page }) => {
  const fake = await fakeGitHub(page);
  await page.goto(ADMIN);
  fake.fail = { status: 401, message: 'Bad credentials' };
  await signIn(page);
  await expect(page.getByRole('alert')).toHaveText(/^GitHub didn’t accept this token/);
  await signIn(page, { secret: '09'.repeat(32) });
  await expect(page.getByRole('alert')).toHaveText(/not one of the public keys this site was built with/);
  await signIn(page);
  await expect(page.getByRole('heading', { name: 'Codes', exact: true })).toBeVisible();
  // The token is kept for this tab only; the key nowhere.
  const stored = await page.evaluate(() => ({ session: sessionStorage.getItem('jellyfesh-pro-codes-token'), local: localStorage.getItem('jellyfesh-pro-codes-token') }));
  expect(stored).toEqual({ session: 'github_pat_test', local: null });
  const everything = await page.evaluate(() => JSON.stringify({ ...sessionStorage }) + JSON.stringify({ ...localStorage }));
  expect(everything).not.toContain(TEST_SECRET);
  await page.getByRole('button', { name: 'Sign Out' }).click();
  await expect(page.getByRole('button', { name: 'Open' })).toBeVisible();
  expect(await page.evaluate(() => sessionStorage.getItem('jellyfesh-pro-codes-token'))).toBeNull();
  // Remember on this device: localStorage.
  await signIn(page, { remember: true });
  await expect(page.getByRole('heading', { name: 'Codes', exact: true })).toBeVisible();
  expect(await page.evaluate(() => localStorage.getItem('jellyfesh-pro-codes-token'))).toBe('github_pat_test');
});
