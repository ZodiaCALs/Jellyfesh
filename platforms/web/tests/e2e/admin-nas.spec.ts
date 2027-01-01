// The Pro server on a NAS in the owner's control panel (website/admin, ADR-0058 §4), served as GitHub
// Pages serves the site, with the compose files of server/pro/nas/ beside the page as the site's build
// puts them: the choice of where it should run, each way in with its steps, the image GitHub makes for
// it, the compose text with this repository's names in it, and the address: what is said when nothing
// answers there, when something else does, and when it is the server; then Use This Server, which
// publishes its address and key in the signed list. GitHub and the servers are stand-ins (admin-fakes.ts).

import { readFile } from 'node:fs/promises';
import { expect, type Page, test } from '@playwright/test';
import { ADMIN, blockEverything, DEPLOYED, entry, type FakeGitHub, fakeGitHub, fakeServer, imaged, newRun, published, publishList, SAMPLE, sample, sampleAccounts, SERVER_KEY, signIn } from './admin-fakes';
import { dialog, everythingIsNamed, goTo, heading, message, row } from './admin-page';

const NAS = 'https://jellyfesh-pro.tail1a2b3.ts.net';
const NAS_KEY = `1:${'7'.repeat(64)}`;

const step = (page: Page, name: string) => page.locator(`#step-${name}`);
const state = (page: Page, name: string) => step(page, name).locator('.step-state');
const line = (page: Page) => page.locator('#page-line');

let github: FakeGitHub;

async function open(page: Page, address = '#/server') {
  await page.goto(`${ADMIN}${address}`);
  await signIn(page);
  await page.waitForLoadState('networkidle');
}

test.beforeEach(async ({ page }) => {
  await blockEverything(page);
  github = await fakeGitHub(page);
});

test('from the choice to a server at home that the apps know', async ({ page, context }) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  await publishList(github, [await entry(SAMPLE.ana, { note: 'Ana Lima', devices: 3 })], { version: 5 });
  const run = newRun();
  imaged(run, 'published');
  github.runs = [run];
  await open(page);
  const homes = page.getByRole('radiogroup', { name: 'Where Should It Run?' });
  // Cloudflare is what is recommended, and its steps are there first.
  await expect(homes.getByRole('radio', { name: 'On Cloudflare Recommended' })).toBeChecked();
  await expect(line(page)).toHaveText('Set-up: 0 of 5 steps done');
  await expect(page.getByText('Choose first, then invite people: a new server starts empty')).toBeVisible();
  await homes.getByRole('radio', { name: 'On My NAS' }).click();
  await expect(line(page)).toHaveText('Set-up: 1 of 6 steps done');
  await expect(page.locator('#permissions')).not.toContainText('Secrets: Read-only');
  // The image is there: GitHub's newest run said so.
  await expect(state(page, 'image')).toHaveText('Done');
  // The free tunnel first, and what its free plan is for.
  const ways = page.getByRole('radiogroup', { name: 'How Do the Apps Reach It?' });
  await expect(ways.getByRole('radio')).toHaveCount(3);
  await expect(ways.getByRole('radio', { name: 'Free Tunnel' })).toBeChecked();
  await expect(ways).toContainText('the free plan is for non-commercial use, so who sells codes needs a paid one');
  await expect(step(page, 'prepare')).toContainText('Get Tailscale Ready');
  await expect(step(page, 'prepare').getByRole('link', { name: 'Open Keys' })).toHaveAttribute('href', 'https://login.tailscale.com/admin/settings/keys');
  // No key is ever asked for here: the only field is the address.
  await expect(page.locator('#page input:not([type="radio"])')).toHaveCount(1);

  // The text, with this repository's names, and the key's place marked where it goes.
  const text = page.locator('#compose-text');
  await expect(text).toContainText('image: ghcr.io/owner/jellyfesh-pro-server:latest');
  await expect(text).toContainText('https://github.com/owner/jellyfesh/blob/main/docs/pro-server.md');
  await expect(text.locator('mark')).toHaveText('tskey-auth-...');
  expect(await text.evaluate((box) => box.querySelector('mark')!.previousSibling!.textContent!.endsWith('TS_AUTHKEY: '))).toBe(true);
  await step(page, 'compose').getByRole('button', { name: 'Copy the Text' }).click();
  await expect(step(page, 'compose').getByRole('button', { name: 'Copied' })).toBeVisible();
  const copied = await page.evaluate(() => navigator.clipboard.readText());
  expect(copied).toBe(await text.textContent());
  const [file] = await Promise.all([page.waitForEvent('download'), step(page, 'compose').getByRole('button', { name: 'Download It' }).click()]);
  expect(file.suggestedFilename()).toBe('docker-compose.yml');
  expect(await readFile(await file.path(), 'utf8')).toBe(copied);
  await expect(step(page, 'start')).toContainText('Disable key expiry');
  for (const [name, part] of [['starting it', 'starting-it'], ['this way in', 'the-free-tunnel-tailscale']]) {
    await expect(step(page, 'start').getByRole('link', { name })).toHaveAttribute('href', `https://github.com/owner/jellyfesh/blob/main/docs/pro-server.md#${part}`);
  }

  // The address: what can't be one, one where nothing answers, one where something else does.
  const address = step(page, 'use').getByRole('textbox', { name: 'Address' });
  const found = page.getByRole('list', { name: 'What is at this address' });
  const check = step(page, 'use').getByRole('button', { name: 'Check the Address' });
  await check.click();
  await expect(found).toContainText('Enter the server’s address first.');
  await address.fill('http://jellyfesh-pro.tail1a2b3.ts.net');
  await check.click();
  await expect(found).toContainText('The address must start with https://');
  await address.fill('192.168.1.20:8787');
  await check.click();
  await expect(found).toContainText('The address needs a name that is known everywhere');
  await address.fill('jellyfesh-pro.tail1a2b3.ts.net');
  await address.press('Enter');
  await expect(found).toContainText('Nothing answers at jellyfesh-pro.tail1a2b3.ts.net.');
  await expect(found).toContainText('it says when the key was used already, or when HTTPS or Funnel isn’t turned on');
  await expect(address).toBeFocused();
  // An error page of the tunnel, which this page may not read; then something else that it may.
  await page.route(`${NAS}/**`, (route) => route.fulfill({ status: 502, contentType: 'text/html', headers: { 'access-control-allow-origin': 'https://elsewhere.example' }, body: 'Bad gateway' }));
  await check.click();
  await expect(found).toContainText('Something answers at jellyfesh-pro.tail1a2b3.ts.net, but it isn’t the Pro server.');
  await expect(found).toContainText('The tunnel works, so look at the log of the container server on the NAS.');
  await page.route(`${NAS}/**`, (route) => route.fulfill({ status: 200, contentType: 'text/html', headers: { 'access-control-allow-origin': '*' }, body: '<h1>My NAS</h1>' }));
  await check.click();
  await expect(found).toContainText(`What answers at ${NAS} is not a Jellyfesh Pro server (it answered 200).`);
  // The server itself, but for another page: nothing is published.
  const server = await fakeServer(page, { url: NAS, keys: NAS_KEY, github });
  server.status = { admin: false };
  await step(page, 'use').getByRole('button', { name: 'Use This Server' }).click();
  await expect(found).toContainText(`Add the line ADMIN_ORIGINS: ${new URL(ADMIN).origin} under environment`);
  expect((await published(github)).version).toBe(5);
  server.status = {};
  await check.click();
  await expect(found).toContainText('The Pro server answers at jellyfesh-pro.tail1a2b3.ts.net.');
  await expect(found).toContainText(`Its public key is ${NAS_KEY.slice(0, 14)}…`);
  expect((await published(github)).version).toBe(5);
  await step(page, 'use').getByRole('button', { name: 'Use This Server' }).click();
  await expect(message(page)).toContainText('Published: the list names the server. Apps learn it at their next launch.');
  expect((await published(github)).server).toEqual({ url: NAS, keys: NAS_KEY });
  await expect(line(page)).toHaveText('Set up and working');
  for (const name of ['image', 'prepare', 'compose', 'start', 'use', 'test']) await expect(state(page, name)).toHaveText('Done');
  const inUse = page.locator('#server-in-use');
  await expect(inUse).toContainText('Its public key is the one in the list');
  await expect(inUse).toContainText('It accepts your signing key.');
  // It is updated on the NAS, not deployed from here.
  await expect(inUse.getByRole('button', { name: 'Deploy Again' })).toHaveCount(0);
  await expect(inUse.getByRole('link', { name: 'How to Update It' })).toHaveAttribute('href', 'https://github.com/owner/jellyfesh/blob/main/docs/pro-server.md#copies-and-updates');
  // The pages ask it now, and the next visit knows where the server is.
  await goTo(page, 'Accounts');
  await expect(page.getByRole('heading', { name: 'No Accounts Yet' })).toBeVisible();
  await page.reload();
  await signIn(page);
  await expect(heading(page, 'Accounts')).toBeVisible();
  await goTo(page, 'Server');
  await expect(homes.getByRole('radio', { name: 'On My NAS' })).toBeChecked();
  await expect(line(page)).toHaveText('Set up and working');
});

test('each way in has its own steps, its text and its words', async ({ page }) => {
  await open(page);
  await page.getByRole('radio', { name: 'On My NAS' }).click();
  const ways = page.getByRole('radiogroup', { name: 'How Do the Apps Reach It?' });
  const text = page.locator('#compose-text');
  await ways.getByRole('radio', { name: 'Cloudflare Tunnel' }).click();
  await expect(step(page, 'prepare')).toContainText('Make the Tunnel');
  await expect(text.locator('mark')).toHaveText('eyJ...');
  await expect(text).toContainText('image: cloudflare/cloudflared:latest');
  await expect(step(page, 'start')).toContainText('http://server:8787');
  await expect(step(page, 'start')).toContainText('Bot Fight Mode must be off');
  await expect(step(page, 'use').getByRole('textbox', { name: 'Address' })).toHaveAttribute('placeholder', 'https://pro.example.com');
  await ways.getByRole('radio', { name: 'My Own Address' }).click();
  await expect(step(page, 'prepare')).toContainText('Get Your Address Ready');
  await expect(text).toContainText('JF_PRO_BEHIND: proxy');
  await expect(text.locator('mark')).toHaveCount(0);
  await expect(step(page, 'start')).toContainText('Reverse Proxy › Create');
  await expect(ways.getByRole('radio', { name: 'My Own Address' })).toBeFocused();
  // Without the files beside the page (a site built by hand) it says where they are.
  await page.route('**/admin/nas/tailscale.yaml', (route) => route.fulfill({ status: 404, body: 'Not Found' }));
  await page.reload();
  await signIn(page);
  await page.getByRole('radio', { name: 'On My NAS' }).click();
  await expect(step(page, 'compose')).toContainText('This website was built without the compose files.');
  await expect(step(page, 'compose').getByRole('link', { name: 'Open It on GitHub' })).toHaveAttribute('href', 'https://github.com/owner/jellyfesh/blob/main/server/pro/nas/tailscale.yaml');
});

test('the image: made from here, private at first, left out without the keys, and failed', async ({ page }) => {
  await page.clock.install();
  await open(page);
  await page.getByRole('radio', { name: 'On My NAS' }).click();
  await expect(state(page, 'image')).toHaveText('To do');
  await expect(step(page, 'image')).toContainText('It hasn’t made one yet');
  // Started here, and followed until it is over. GitHub keeps the new package private.
  github.next = null;
  await step(page, 'image').getByRole('button', { name: 'Make the Image' }).click();
  await expect(message(page)).toContainText('GitHub makes the image now.');
  expect(github.calls.find((c) => c.method === 'POST' && c.path.endsWith('/dispatches'))?.body).toEqual({ ref: 'main', return_run_details: true });
  await expect(state(page, 'image')).toHaveText('Running');
  imaged(github.runs[0], 'private');
  await page.clock.runFor(16_000);
  await expect(state(page, 'image')).toHaveText('To do');
  await expect(step(page, 'image')).toContainText('GitHub keeps a new package private');
  await expect(step(page, 'image').getByRole('link', { name: 'Open the Package’s Settings' })).toHaveAttribute('href', 'https://github.com/users/owner/packages/container/jellyfesh-pro-server/settings');
  // A run without the public keys, then one that failed, then a good one.
  for (const [how, where, said] of [
    ['missing', 'To do', 'JF_LICENCE_PUBLIC_KEYS isn’t set'],
    ['failed', 'Failed', 'The variable must be key-id:hex entries'],
    ['published', 'Done', 'ghcr.io/owner/jellyfesh-pro-server:0.2.0'],
  ] as const) {
    const run = newRun();
    imaged(run, how);
    github.runs.unshift(run);
    await step(page, 'image').getByRole('button', { name: 'Check Again' }).click();
    await expect(state(page, 'image')).toHaveText(where);
    await expect(step(page, 'image')).toContainText(said);
  }
  // The image is no part of the deploy to Cloudflare, and a failed one is no failed deploy.
  imaged(github.runs[0], 'failed');
  await page.getByRole('radio', { name: 'On Cloudflare' }).click();
  await step(page, 'secrets').getByRole('button', { name: 'Check Again' }).click();
  await expect(step(page, 'deploy')).toContainText('deployed nothing');
  await expect(state(page, 'deploy')).not.toHaveText('Failed');
});

test('a token that may not start workflows: the image is made on GitHub', async ({ page }) => {
  github.may = { secrets: false, actions: false };
  await open(page);
  await page.getByRole('radio', { name: 'On My NAS' }).click();
  await step(page, 'image').getByRole('button', { name: 'Make the Image' }).click();
  await expect(step(page, 'image')).toContainText('This GitHub token may not start workflows');
  await expect(step(page, 'image').getByRole('link', { name: 'Open the Workflow on GitHub' }).first()).toHaveAttribute('href', 'https://github.com/owner/jellyfesh/actions/workflows/pro-server.yml');
});

test('moving home asks first when the accounts would stay behind', async ({ page }) => {
  const cloud = await fakeServer(page, { url: DEPLOYED, github });
  const hash = await sample(github, cloud, { named: true });
  await sampleAccounts(cloud, hash);
  await fakeServer(page, { url: NAS, keys: NAS_KEY, github });
  await open(page);
  await expect(page.getByRole('radio', { name: 'On Cloudflare Recommended' })).toBeChecked();
  await page.getByRole('radio', { name: 'On My NAS' }).click();
  await expect(step(page, 'use')).toContainText('The list names jellyfesh-pro.example-owner.workers.dev now.');
  await step(page, 'use').getByRole('textbox', { name: 'Address' }).fill(NAS);
  await step(page, 'use').getByRole('button', { name: 'Use This Server' }).click();
  await expect(dialog(page)).toContainText('Your 6 accounts are on jellyfesh-pro.example-owner.workers.dev and stay there');
  await page.keyboard.press('Escape');
  await expect(message(page)).toContainText('Nothing was published');
  expect((await published(github)).server).toEqual({ url: DEPLOYED, keys: SERVER_KEY });
  await step(page, 'use').getByRole('button', { name: 'Use This Server' }).click();
  await dialog(page).getByRole('button', { name: 'Use This Server' }).click();
  await expect(message(page)).toContainText('Published: the list names the server.');
  expect((await published(github)).server).toEqual({ url: NAS, keys: NAS_KEY });
  // The new one has none of them; the codes are all there.
  await goTo(page, 'Accounts');
  await expect(page.getByRole('heading', { name: 'No Accounts Yet' })).toBeVisible();
  await goTo(page, 'Codes');
  await expect(row(page, 'Ana Lima')).toContainText('0 of 3');
  // One that has the same key is the same server at another address: nothing to ask.
  const moved = 'https://pro.example.org:8443';
  await fakeServer(page, { url: moved, keys: NAS_KEY, github });
  await goTo(page, 'Server');
  await page.locator('#step-use-title').click();
  await step(page, 'use').getByRole('textbox', { name: 'Address' }).fill(moved);
  await step(page, 'use').getByRole('button', { name: 'Use This Server' }).click();
  await expect.poll(async () => (await published(github)).server).toEqual({ url: moved, keys: NAS_KEY });
});

test.describe('the NAS’s steps on a phone', () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true });

  test('fit, and everything has a name', async ({ page }) => {
    const run = newRun();
    imaged(run, 'private');
    github.runs = [run];
    await open(page);
    await page.getByRole('radio', { name: 'On My NAS' }).tap();
    for (const way of ['Cloudflare Tunnel', 'My Own Address', 'Free Tunnel']) {
      await page.getByRole('radio', { name: way }).tap();
      await expect(page.locator('#compose-text')).toBeVisible();
      await page.waitForLoadState('networkidle');
      expect(await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth)).toBe(0);
      await everythingIsNamed(page);
    }
  });
});
