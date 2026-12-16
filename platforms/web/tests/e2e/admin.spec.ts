// The owner's controller for Pro codes (website/admin, ADR-0032 §4, ADR-0043), served as GitHub Pages
// serves the site (tests/mock/site.mjs), against a mocked GitHub API and a mocked Pro server: sign in
// with a token and the TEST signing key ([7; 32], key id 3, never a release key), make the branch
// with the first code, add codes with a limit and an expiry, check, remove, restore and delete them,
// turn the switch; a code's details with its devices and history, Sign Out, changing its expiry,
// limit and note, and showing it again; each failure in the owner's words; the token kept in memory
// only, or remembered sealed with the signing key, and forgotten when it doesn't open. Every list it
// publishes is checked with the controller's own code, as the apps check it, and every request to
// the Pro server with the owner's public key.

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

/** Everything this origin keeps in the tab's storage, as text. */
function storedText(page: Page): Promise<string> {
  return page.evaluate(() => JSON.stringify({ ...sessionStorage }) + JSON.stringify({ ...localStorage }));
}

/** The list the fake GitHub holds, checked as the apps check it. */
async function published(fake: Fake) {
  const checked = await codes.verifyList(fake.file!.text, TEST_KEYS);
  expect(checked.error).toBeUndefined();
  return checked.list!;
}

/** The Pro server's address in the site's config (tests/mock/site.mjs): local, and answered only by
 * the routes below. */
const SERVER = 'http://127.0.0.1:4661';

/** Nothing leaves this computer: any request to a host other than this one is aborted, unless a
 * test's own route (fakeGitHub, fakeServer) answers it; the Pro server answers empty by default. */
test.beforeEach(async ({ page }) => {
  await page.route(
    (url) => !['127.0.0.1', 'localhost'].includes(url.hostname),
    (route) => route.abort('blockedbyclient'),
  );
  await page.route(`${SERVER}/**`, (route) =>
    route.fulfill({ status: 200, contentType: 'application/json', headers: { 'access-control-allow-origin': 'http://127.0.0.1:4660' }, body: JSON.stringify({ codes: [], devices: [], events: [], ok: true }) }),
  );
});

/** The Pro server as the fake holds it: devices and history by code, and the operations asked. */
interface FakeServer {
  devices: Map<string, any[]>;
  events: Map<string, any[]>;
  ops: any[];
  fail: number | null;
}

/** A fake Pro server: checks each admin request's signature with the owner's public key, refuses a
 * nonce seen before, and answers as the Worker does (server/pro/src/index.ts). */
async function fakeServer(page: Page): Promise<FakeServer> {
  const fake: FakeServer = { devices: new Map(), events: new Map(), ops: [], fail: null };
  const verifying = await crypto.subtle.importKey('raw', TEST_KEYS[0].bytes!, { name: 'Ed25519' }, false, ['verify']);
  const nonces = new Set<string>();
  await page.route(`${SERVER}/**`, async (route: Route) => {
    const request = route.request();
    const json = (status: number, value: unknown) =>
      route.fulfill({ status, contentType: 'application/json', headers: { 'access-control-allow-origin': 'http://127.0.0.1:4660' }, body: JSON.stringify(value) });
    if (request.method() !== 'POST' || new URL(request.url()).pathname !== '/v1/admin') return json(404, { error: 'not-found' });
    const body = JSON.parse(request.postData()!);
    const valid = await crypto.subtle.verify({ name: 'Ed25519' }, verifying, codes.unhex(body.signature)!, new TextEncoder().encode(`jellyfesh pro admin v1\0${body.payload}`));
    const op = JSON.parse(body.payload);
    if (!valid || body.key_id !== 3) return json(401, { error: 'bad-signature' });
    if (nonces.has(op.nonce)) return json(401, { error: 'replayed' });
    nonces.add(op.nonce);
    fake.ops.push(op);
    if (fake.fail) return json(fake.fail, { error: 'down' });
    const devices = fake.devices.get(op.hash) ?? [];
    const events = fake.events.get(op.hash) ?? [];
    switch (op.op) {
      case 'summary':
        return json(200, {
          codes: [...fake.devices].map(([hash, list]) => ({ hash, active: list.filter((d) => d.state === 'active').length, signed_out: list.filter((d) => d.state !== 'active').length, last_ms: 0 })),
        });
      case 'devices':
        return json(200, { devices });
      case 'history':
        return json(200, { events });
      case 'sign_out': {
        const device = devices.find((d) => d.device === op.device && d.state === 'active');
        if (device) {
          device.state = 'signed_out';
          device.signed_out_ms = Date.now();
          events.unshift({ at_ms: Date.now(), kind: 'sign_out', device: op.device, detail: { platform: device.platform, os: device.os, model: device.model, app: device.app }, ip: null, country: null, city: null });
          fake.events.set(op.hash, events);
        }
        return json(200, { signed_out: !!device });
      }
      case 'log':
        events.unshift({ at_ms: Date.now(), kind: op.kind, device: null, detail: { from: op.from, to: op.to }, ip: null, country: null, city: null });
        fake.events.set(op.hash, events);
        return json(200, { ok: true });
      case 'forget':
        fake.devices.delete(op.hash);
        fake.events.delete(op.hash);
        return json(200, { ok: true });
      default:
        return json(400, { error: 'unknown-op' });
    }
  });
  return fake;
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
  await fakeServer(page);
  await page.goto(ADMIN);
  await signIn(page);
  await expect(page.getByRole('heading', { name: 'Codes', exact: true })).toBeVisible();
  await expect(page.getByText('No list yet: adding the first code makes it.')).toBeVisible();
  await expect(page.getByRole('switch', { name: 'Check codes at every launch' })).toBeChecked();

  // The first code, with a note only the owner can read.
  await page.locator('#add-form').getByLabel('Note').fill('Kim, Kickstarter backer');
  await page.getByRole('button', { name: 'Add Code' }).click();
  const shown = page.locator('#new-code-text');
  await expect(shown).toHaveText(/^[0-9A-HJKMNP-TV-Z]{5}(-[0-9A-HJKMNP-TV-Z]{5}){3}$/);
  const first = (await shown.textContent())!;
  await expect(page.getByText('Copy it and give it to its holder; its details can show it again.')).toBeVisible();
  // A branch of its own: a commit with no parent, then the ref.
  expect(fake.branchCommits).toEqual([{ message: 'Pro codes: one added', parents: [] }]);
  expect(fake.calls.map((c) => `${c.method} ${c.path.split('?')[0].replace(API, '')}`)).toContain('POST /repos/owner/jellyfesh/git/refs');
  let list = await published(fake);
  expect(list.version).toBe(1);
  expect(list.format).toBe(2);
  expect(list.check_at_launch).toBe(true);
  expect(list.codes.map((c: { hash: string }) => c.hash)).toEqual([await codes.hashCode(codes.normalise(first)!)]);
  // Format 2: the lock of its proof, the default limit, and the code kept sealed for its details.
  const entry = list.codes[0] as any;
  expect(entry.lock).toBe(await codes.lockOf(codes.normalise(first)!));
  expect(entry.devices).toBe(3);
  expect(entry.expires_ms).toBeUndefined();
  const key = await codes.signingKey(TEST_SECRET, 3);
  expect(await codes.openCode(key.codeKey, entry.hash, entry.code)).toBe(codes.normalise(first));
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
  await page.locator('#check-form').getByLabel('Code', { exact: true }).fill(first.toLowerCase().replace(/-/g, ' '));
  await page.getByRole('button', { name: 'Check', exact: true }).click();
  await expect(page.locator('#check-result')).toHaveText(new RegExp(`^${first} is listed: added .+, for Kim, Kickstarter backer\\.$`));
  await page.locator('#check-form').getByLabel('Code', { exact: true }).fill('ZZZZZ-YYYYY-XXXXX-WWWWW');
  await page.getByRole('button', { name: 'Check', exact: true }).click();
  await expect(page.locator('#check-result')).toHaveText('ZZZZZ-YYYYY-XXXXX-WWWWW is not listed.');
  await page.locator('#check-form').getByLabel('Code', { exact: true }).fill('JFP1-NOPE');
  await page.getByRole('button', { name: 'Check', exact: true }).click();
  await expect(page.locator('#check-result')).toHaveText('That doesn’t look like a Jellyfesh code.');

  // The switch off: a new list says so.
  await page.getByRole('switch', { name: 'Check codes at every launch' }).uncheck();
  await expect(page.getByText('Published: apps stop checking codes and keep their last answer.')).toBeVisible();
  expect((await published(fake)).check_at_launch).toBe(false);

  // Remove the first code from its details: it asks first, and stays in the list as removed.
  await row.getByRole('button', { name: /^Details of the code added/ }).click();
  await expect(page.getByRole('heading', { name: 'Code for Kim, Kickstarter backer' })).toBeVisible();
  page.once('dialog', (dialog) => void dialog.accept());
  await page.getByRole('button', { name: 'Remove Code' }).click();
  await expect(page.getByText('Published: the code is removed.', { exact: false })).toBeVisible();
  list = await published(fake);
  const firstHash = await codes.hashCode(codes.normalise(first)!);
  expect(list.codes.find((c: any) => c.hash === firstHash)?.removed).toMatch(/^\d{4}-\d{2}-\d{2}$/);
  expect(list.check_at_launch).toBe(false);
  // Restore it, then delete it for good.
  await page.getByRole('button', { name: 'Restore Code' }).click();
  await expect(page.getByText('Published: the code is listed again.')).toBeVisible();
  expect((await published(fake)).codes.find((c: any) => c.hash === firstHash)?.removed).toBeUndefined();
  page.once('dialog', (dialog) => void dialog.accept());
  await page.getByRole('button', { name: 'Remove Code' }).click();
  await expect(page.getByRole('button', { name: 'Delete for Good' })).toBeVisible();
  page.once('dialog', (dialog) => void dialog.accept());
  await page.getByRole('button', { name: 'Delete for Good' }).click();
  await expect(page.getByText('Published: the code is deleted.')).toBeVisible();
  list = await published(fake);
  expect(list.codes.map((c: { hash: string }) => c.hash)).toEqual([await codes.hashCode(codes.normalise(second)!)]);
  await expect(page.getByText(/^1 code · list version 7/)).toBeVisible();
});

test('a code’s details: its devices and history from the Pro server, Sign Out, expiry, limit, note, and the code again', async ({ page }) => {
  const fake = await fakeGitHub(page);
  const server = await fakeServer(page);
  await page.goto(ADMIN);
  await signIn(page);
  await expect(page.getByText(`Pro server: ${SERVER}.`)).toBeVisible();
  // A code with a limit of 2 and an expiry.
  const add = page.locator('#add-form');
  await add.getByLabel('Note').fill('Ana');
  await add.getByLabel('Device Limit').fill('2');
  await add.getByLabel('Expires').fill('2027-03-31');
  await page.getByRole('button', { name: 'Add Code' }).click();
  await expect(page.locator('#new-code-text')).toHaveText(/-/);
  const shown = (await page.locator('#new-code-text').textContent())!;
  let entry = (await published(fake)).codes[0] as any;
  expect(entry.devices).toBe(2);
  expect(entry.expires_ms).toBe(Date.UTC(2027, 3, 1));
  expect(server.ops.find((o) => o.op === 'log')).toMatchObject({ hash: entry.hash, kind: 'added' });
  // Two devices signed in, as the server recorded them.
  server.devices.set(entry.hash, [
    { device: '0123456789abcdef0123456789abcdef', state: 'active', platform: 'macos', os: 'macOS 15.2', model: 'Mac14,2', app: '0.1.1', ip: '203.0.113.7', country: 'NZ', city: 'Wellington', first_ms: Date.UTC(2026, 11, 9), last_ms: Date.UTC(2026, 11, 15), signed_out_ms: null },
    { device: 'fedcba9876543210fedcba9876543210', state: 'active', platform: 'android', os: 'Android 15', model: 'Pixel 9', app: '0.1.1', ip: '2001:db8::1', country: 'JP', city: 'Osaka', first_ms: Date.UTC(2026, 11, 10), last_ms: Date.UTC(2026, 11, 14), signed_out_ms: null },
  ]);
  server.events.set(entry.hash, [
    { at_ms: Date.UTC(2026, 11, 11), kind: 'limit', device: 'aaaaaaaaaaaaaaaabbbbbbbbbbbbbbbb', detail: { platform: 'windows', os: 'Windows 11', model: 'Surface Laptop 7', app: '0.1.1' }, ip: '198.51.100.9', country: 'DE', city: 'Berlin' },
    { at_ms: Date.UTC(2026, 11, 9), kind: 'sign_in', device: '0123456789abcdef0123456789abcdef', detail: { platform: 'macos', os: 'macOS 15.2', model: 'Mac14,2', app: '0.1.1' }, ip: '203.0.113.7', country: 'NZ', city: 'Wellington' },
  ]);
  await page.getByRole('button', { name: 'Reload' }).click();
  const row = page.getByRole('row').filter({ hasText: 'Ana' });
  await expect(row).toContainText('2 of 2');
  await expect(row).toContainText('Active');
  await row.getByRole('button', { name: /^Details/ }).click();
  await expect(page.getByRole('heading', { name: 'Code for Ana' })).toBeVisible();
  await expect(page.locator('#facts')).toContainText('(UTC)');
  // Every device with all it said, and the history.
  const mac = page.locator('#devices-table tr').filter({ hasText: 'Mac14,2' });
  await expect(mac).toContainText('macOS 15.2');
  await expect(mac).toContainText('203.0.113.7 · Wellington');
  await expect(mac).toContainText('0.1.1');
  await expect(page.locator('#history-table')).toContainText('Refused: the code was at its device limit');
  await expect(page.locator('#history-table')).toContainText('Surface Laptop 7');
  await expect(page.locator('#history-table')).toContainText('198.51.100.9 · Berlin');
  // Sign Out the phone: the server is asked, and the history says so.
  page.once('dialog', (dialog) => void dialog.accept());
  await page.getByRole('button', { name: /^Sign out Pixel 9/ }).click();
  await expect(page.getByText('Signed out: Pixel 9 loses Pro at its next check.')).toBeVisible();
  expect(server.ops.find((o) => o.op === 'sign_out')).toMatchObject({ hash: entry.hash, device: 'fedcba9876543210fedcba9876543210' });
  await expect(page.locator('#devices-table tr').filter({ hasText: 'Pixel 9' })).toContainText('Signed out');
  await expect(page.locator('#history-table')).toContainText('Signed out by you');
  // Extend the expiry, then remove it; raise the limit; change the note.
  await page.locator('#expiry-day').fill('2027-12-31');
  await page.getByRole('button', { name: 'Save Expiry' }).click();
  await expect(page.getByText(/^Published: the code works through/)).toBeVisible();
  entry = (await published(fake)).codes[0];
  expect(entry.expires_ms).toBe(Date.UTC(2028, 0, 1));
  expect(server.ops.filter((o) => o.op === 'log').at(-1)).toMatchObject({ kind: 'expiry', from: Date.UTC(2027, 3, 1), to: Date.UTC(2028, 0, 1) });
  await page.locator('#expiry-day').fill('');
  await page.getByRole('button', { name: 'Save Expiry' }).click();
  await expect(page.getByText('Published: the code no longer expires.', { exact: false })).toBeVisible();
  expect(((await published(fake)).codes[0] as any).expires_ms).toBeUndefined();
  await page.locator('#limit-count').fill('5');
  await page.getByRole('button', { name: 'Save Limit' }).click();
  await expect(page.getByText('Published: the code may be signed in on 5 devices.', { exact: false })).toBeVisible();
  expect(((await published(fake)).codes[0] as any).devices).toBe(5);
  expect(server.ops.filter((o) => o.op === 'log').at(-1)).toMatchObject({ kind: 'limit_changed', from: 2, to: 5 });
  await page.locator('#note-text').fill('Ana Lima');
  await page.getByRole('button', { name: 'Save Note' }).click();
  await expect(page.getByRole('heading', { name: 'Code for Ana Lima' })).toBeVisible();
  expect(fake.file!.text).not.toContain('Ana');
  // Show the code again.
  await page.getByRole('button', { name: 'Show Code' }).click();
  await expect(page.locator('#shown-code')).toHaveText(shown);
  // The server down: the details say so; changes to the list still publish.
  server.fail = 503;
  await page.getByRole('button', { name: 'Back to the List' }).click();
  await page.getByRole('row').filter({ hasText: 'Ana Lima' }).getByRole('button', { name: /^Details/ }).click();
  await expect(page.locator('#devices-line')).toHaveText('The Pro server answered 503 (down).');
  await page.locator('#limit-count').fill('4');
  await page.getByRole('button', { name: 'Save Limit' }).click();
  await expect(page.getByText(/didn’t record it in the history/)).toBeVisible();
  expect(((await published(fake)).codes[0] as any).devices).toBe(4);
});

test('a list made earlier opens with its notes; another key’s list is refused', async ({ page }) => {
  const fake = await fakeGitHub(page);
  await fakeServer(page);
  const key = await codes.signingKey(TEST_SECRET, 3);
  const hash = await codes.hashCode(codes.normalise('7K3QF-9XH2M-R4TWZ-0CBND')!);
  const entry = { hash, added: '2026-12-05', note: await codes.sealNote(key.noteKey, hash, 'Sato') };
  fake.file = { text: await codes.signList(codes.payloadText({ version: 9, updated_ms: Date.UTC(2026, 11, 5), check_at_launch: true, codes: [entry] }), key), sha: 'old' };
  await page.goto(ADMIN);
  await signIn(page);
  await expect(page.getByText(/^1 code · list version 9/)).toBeVisible();
  await expect(page.getByRole('cell', { name: 'Sato', exact: true })).toBeVisible();
  // v0.1.0's format: the page says the next change publishes format 2.
  await expect(page.getByText(/^This list is in v0\.1\.0’s format/)).toBeVisible();
  // Its code was never kept, and with no lock it can't have a limit.
  await page.getByRole('row').filter({ hasText: 'Sato' }).getByRole('button', { name: /^Details/ }).click();
  await expect(page.getByText('This code was added before codes were kept in the list, so it can’t be shown again.')).toBeVisible();
  await expect(page.locator('#limit-count')).toBeDisabled();
  await page.getByRole('button', { name: 'Back to the List' }).click();
  // A conflict: the list changed on GitHub meanwhile.
  fake.file.sha = 'changed-elsewhere';
  await page.getByRole('button', { name: 'Add Code' }).click();
  await expect(page.getByRole('alert')).toHaveText(/^The list changed on GitHub since this page read it\. Reload, then try again/);
  await page.getByRole('button', { name: 'Reload' }).click();
  await page.getByRole('button', { name: 'Add Code' }).click();
  await expect(page.getByText(/^2 codes · list version 10/)).toBeVisible();
  // Now format 2, the earlier entry as it was.
  const list = await published(fake);
  expect(list.format).toBe(2);
  expect(list.codes.find((c: any) => c.hash === hash)).toEqual(entry);
  await expect(page.getByText(/^This list is in v0\.1\.0’s format/)).toBeHidden();

  // A list signed by a key the site doesn't know can't be changed here.
  const stranger = await codes.signingKey('09'.repeat(32), 3);
  fake.file = { text: await codes.signList(codes.payloadText({ version: 1, updated_ms: 1, check_at_launch: true, codes: [] }), stranger), sha: 's' };
  await page.goto(ADMIN);
  await signIn(page);
  await expect(page.getByRole('alert')).toHaveText(/has a signature that doesn’t match, so it can’t be changed from here/);
  await expect(page.getByRole('heading', { name: 'Codes', exact: true })).toBeHidden();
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
  await expect(page.getByRole('heading', { name: 'Codes', exact: true })).toBeVisible();
  // Neither the token nor the key is stored, not even for the session: other pages of the site's
  // address (Jellyfesh Web at /app/) could read sessionStorage in this tab.
  expect(await storedText(page)).not.toContain('github_pat_test');
  expect(await storedText(page)).not.toContain(TEST_SECRET);
  await page.getByRole('button', { name: 'Sign Out' }).click();
  await expect(page.getByRole('button', { name: 'Open' })).toBeVisible();
  await expect(page.getByLabel('GitHub Token')).toHaveValue('');
  await expect(page.getByText(/^A token is remembered on this device/)).toBeHidden();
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
  expect(await storedText(page)).not.toContain('github_pat_old');

  await signIn(page, { remember: true });
  await expect(page.getByRole('heading', { name: 'Codes', exact: true })).toBeVisible();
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
  await expect(page.getByLabel('Remember the token on this device')).toBeChecked();
  const before = fake.calls.length;
  await page.getByLabel('Signing Key').fill(TEST_SECRET);
  await page.getByRole('button', { name: 'Open' }).click();
  await expect(page.getByRole('heading', { name: 'Codes', exact: true })).toBeVisible();
  expect(fake.calls.length).toBeGreaterThan(before);
  expect(fake.calls.slice(before).every((c) => c.auth === 'Bearer github_pat_test')).toBe(true);
  expect(await page.evaluate(() => localStorage.getItem('jellyfesh-pro-codes-token-sealed'))).toBe(sealed);

  // Forget Token, from the codes.
  await page.getByRole('button', { name: 'Forget Token' }).click();
  await expect(page.getByText('The token is no longer remembered on this device.')).toBeVisible();
  expect(await page.evaluate(() => localStorage.getItem('jellyfesh-pro-codes-token-sealed'))).toBeNull();
  await expect(page.getByRole('button', { name: 'Forget Token' })).toBeHidden();
});

test('a remembered token that doesn’t open, or that GitHub refuses, is forgotten; so is one Forget Token drops', async ({ page }) => {
  const fake = await fakeGitHub(page);
  const sealedNow = () => page.evaluate(() => localStorage.getItem('jellyfesh-pro-codes-token-sealed'));
  const openWithKeyOnly = async () => {
    await page.getByLabel('Signing Key').fill(TEST_SECRET);
    await page.getByRole('button', { name: 'Open' }).click();
  };
  await page.goto(ADMIN);
  await signIn(page, { remember: true });
  await expect(page.getByRole('heading', { name: 'Codes', exact: true })).toBeVisible();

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
  await expect(page.getByRole('heading', { name: 'Codes', exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Sign Out' }).click();
  fake.fail = { status: 401, message: 'Bad credentials' };
  await openWithKeyOnly();
  await expect(page.getByRole('alert')).toHaveText(/The remembered token was forgotten: paste a new one\.$/);
  expect(await sealedNow()).toBeNull();

  // Forget Token before signing in.
  await page.evaluate((value) => localStorage.setItem('jellyfesh-pro-codes-token-sealed', value), other);
  await page.reload();
  await page.getByRole('button', { name: 'Forget Token' }).click();
  await expect(page.getByText('The token is no longer remembered on this device.')).toBeVisible();
  expect(await sealedNow()).toBeNull();
  await expect(page.getByText(/^A token is remembered on this device/)).toBeHidden();
});
