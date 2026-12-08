// Jellyfesh Pro codes in Jellyfesh Web (ADR-0032; docs/ui.md "Settings"), against the mock code
// list (tests/mock/procodes.mjs: the owner's list as GitHub serves it, signed with the test seed):
// Enter Code with a listed code and with one the list doesn't list, every visit's check (removed,
// listed again, unreachable within the grace period, Check Again), the switch off, and Remove Code.
// The build must read the mock (JF_PRO_CODES_URL) and know the test key (JF_LICENCE_PUBLIC_KEYS), as
// .github/workflows/web.yml builds it for the tests. The list's request carries no code.

import { expect, type Page, type Request, test } from '@playwright/test';
import { TEST_CODE } from '../mock/procodes.mjs';
import { nav, openApp } from './helpers';

const LIST = 'http://127.0.0.1:4650';

test.describe.configure({ mode: 'serial' });

let page: Page;
const listRequests: Request[] = [];

/** What the mock list serves from now on. */
async function setList(change: { codes?: string[]; check_at_launch?: boolean; status?: number }) {
  const response = await fetch(`${LIST}/__mock/pro-codes`, { method: 'POST', body: JSON.stringify(change) });
  expect(response.status).toBe(204);
}

async function openPro() {
  await nav(page, 'Settings').click();
  await page.getByRole('tab', { name: 'Extensions' }).click();
  await expect(page.getByRole('heading', { name: 'Jellyfesh Pro' })).toBeVisible();
}

/** A new visit (the address without the last section's #): the page loads again and checks the
 * code in the background. */
async function visitAgain() {
  await page.goto('./?e2e');
  await expect(page.getByRole('heading', { name: 'Home', level: 1 })).toBeVisible();
  await openPro();
}

test.beforeAll(async ({ browser }) => {
  await setList({ codes: [TEST_CODE], check_at_launch: true, status: 200 });
  page = await browser.newPage();
  page.on('request', (request) => {
    if (request.url().includes('/pro-codes/')) listRequests.push(request);
  });
  await openApp(page);
});

test.afterAll(async () => {
  await setList({ codes: [TEST_CODE], check_at_launch: true, status: 200 });
});

test('a code the list does not list is refused, and a listed one turns Pro on', async () => {
  await openPro();
  await expect(page.getByText('AI Lyrics, AI Sorting and Customize are part of Jellyfesh Pro.')).toBeVisible();
  expect(listRequests).toHaveLength(0);
  await page.getByRole('button', { name: 'Enter Code…' }).click();
  const sheet = page.getByRole('dialog', { name: 'Enter Code' });
  await sheet.getByLabel('Code').fill('A1B2C-D3E4F-G5H6J-K7M8N');
  await sheet.getByRole('button', { name: 'Activate' }).click();
  await expect(sheet.getByRole('alert')).toHaveText('This code isn’t valid. If you just got it, try again in a few minutes.');
  // As typed: lower case, spaces, an O for the zero.
  await sheet.getByLabel('Code').fill('testc ode00 00000 jfweb');
  await sheet.getByRole('button', { name: 'Activate' }).click();
  await expect(sheet).toBeHidden();
  await expect(page.getByText('Jellyfesh Pro is on.')).toBeVisible();
  await expect(page.getByText('Pro is on · code …-JFWEB · checked today')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Remove Code…' })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Enter Code…' })).toHaveCount(0);
  // Only the code's hash and last group are kept; the list's address carried nothing.
  const kept = await page.evaluate(() => localStorage.getItem('jellyfesh.pro-code') ?? '');
  expect(kept).toContain('JFWEB');
  expect(kept).not.toContain('TESTC');
  for (const request of listRequests) {
    expect(request.method()).toBe('GET');
    expect(new URL(request.url()).search).toBe('');
    expect(JSON.stringify(await request.allHeaders()).toUpperCase()).not.toContain('TESTC');
  }
});

test('every visit checks: a removed code turns Pro off, and listed again it comes back', async () => {
  await setList({ codes: [] });
  await visitAgain();
  await expect(page.getByText('This code was removed, so Pro is off.')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Enter Code…' })).toBeVisible();
  expect(await page.evaluate(() => (globalThis as any).jellyfesh.pro.active)).toBe(false);
  await setList({ codes: [TEST_CODE] });
  await visitAgain();
  await expect(page.getByText('Pro is on · code …-JFWEB · checked today')).toBeVisible();
});

test('a list that can’t be read keeps Pro on for now, and Check Again tries again', async () => {
  await setList({ status: 503 });
  await visitAgain();
  await expect(page.getByText(/^Couldn’t check your code; Pro stays on until .+\.$/)).toBeVisible();
  expect(await page.evaluate(() => (globalThis as any).jellyfesh.pro.active)).toBe(true);
  await setList({ status: 200 });
  await page.getByRole('button', { name: 'Check Again' }).click();
  await expect(page.getByText('Pro is on · code …-JFWEB · checked today')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Check Again' })).toHaveCount(0);
});

test('with the switch off nothing is revoked', async () => {
  await setList({ codes: [], check_at_launch: false });
  await visitAgain();
  await expect(page.getByText('Pro is on · code …-JFWEB · checked today')).toBeVisible();
  await expect.poll(() => page.evaluate(() => (globalThis as any).jellyfesh.pro.snapshot.code?.check_at_launch)).toBe(false);
  await setList({ codes: [TEST_CODE], check_at_launch: true });
});

test('Remove Code asks first, then forgets the code', async () => {
  await page.getByRole('button', { name: 'Remove Code…' }).click();
  const confirm = page.getByRole('dialog', { name: 'Remove the Code?' });
  await expect(confirm.getByText('Pro features stop until you enter a code or buy Jellyfesh Pro.')).toBeVisible();
  await confirm.getByRole('button', { name: 'Remove Code' }).click();
  await expect(page.getByText('AI Lyrics, AI Sorting and Customize are part of Jellyfesh Pro.')).toBeVisible();
  const before = listRequests.length;
  await visitAgain();
  await expect(page.getByText('AI Lyrics, AI Sorting and Customize are part of Jellyfesh Pro.')).toBeVisible();
  expect(listRequests.length, 'no code: no visit reads the list').toBe(before);
});
