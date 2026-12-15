// The welcome guide (ADR-0042; docs/ui.md, "Welcome Guide"): it opens when the page first opens
// (test runs keep it shut unless the address asks for it with &welcome), says where Jellyfesh Web
// runs, what is free, what Jellyfesh Pro adds and how it is unlocked, and privacy in short, with
// the legal pages as links; once closed it stays closed, and Settings › About › Welcome Guide…
// opens it again.

import { expect, test } from '@playwright/test';
import { nav } from './helpers';

test('the welcome guide opens once, then from Settings › About', async ({ page }) => {
  await page.goto('./?e2e&welcome');
  const guide = page.getByRole('dialog', { name: 'Welcome to Jellyfesh' });
  await expect(guide).toBeVisible();
  await expect(guide.getByText(/^Jellyfesh Web runs in this browser: nothing is installed/)).toBeVisible();
  await expect(guide.getByText(/^Everything but Jellyfesh Pro:/)).toBeVisible();
  await expect(guide.getByText(/^AI Lyrics makes synced lyrics for any song\./)).toBeVisible();
  await expect(guide.getByText(/^No account, no analytics, no tracking/)).toBeVisible();
  await expect(guide.getByText(/The check sends no code and nothing that identifies you/)).toBeVisible();
  await guide.getByRole('button', { name: 'Continue' }).click();
  await expect(guide).toBeHidden();
  const seen = await page.evaluate(() => JSON.parse(localStorage.getItem('jf.settings') ?? '{}').welcome_seen);
  expect(seen).toBe(true);

  // Seen: the next visit opens on Home.
  await page.reload();
  await expect(page.getByRole('heading', { name: 'Home', level: 1 })).toBeVisible();
  await expect(page.getByRole('dialog', { name: 'Welcome to Jellyfesh' })).toHaveCount(0);

  await nav(page, 'Settings').click();
  await page.getByRole('tab', { name: 'About' }).click();
  await page.getByRole('button', { name: 'Welcome Guide…' }).click();
  await expect(guide).toBeVisible();
  await guide.getByRole('button', { name: 'Close' }).click();
  await expect(guide).toBeHidden();
});
