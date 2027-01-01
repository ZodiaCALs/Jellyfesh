// What the tests of the owner's control panel (website/admin) do on its pages over and over: going from
// one to another, finding a row, answering a question, making a code.

import { expect, type Page } from '@playwright/test';

export const DAY = 86_400_000;

export const heading = (page: Page, name: string | RegExp) => page.getByRole('heading', { name, exact: true, level: 1 });
export const message = (page: Page) => page.locator('#message');
export const dialog = (page: Page) => page.getByRole('dialog');
export const row = (page: Page, text: string) => page.getByRole('row').filter({ hasText: text });
/** Opens one of the panel's pages from its navigation. */
export async function goTo(page: Page, name: string) {
  await page.getByRole('navigation', { name: 'Pages' }).getByRole('link', { name, exact: true }).click();
  await expect(heading(page, name)).toBeVisible();
}
/** Every movement has come to rest. */
export const atRest = (page: Page) => expect.poll(() => page.evaluate(() => document.getAnimations().filter((a) => a.effect!.getTiming().iterations !== Infinity).length + document.querySelectorAll('#leaving > *').length)).toBe(0);
/** Says yes in the question the panel asks. */
export const sayYes = (page: Page, name: string) => dialog(page).getByRole('button', { name, exact: true }).click();
/** New Code with what `fields` say; returns the code, its dialog closed. */
export async function newCode(page: Page, fields: { note?: string; limit?: string; expires?: string } = {}) {
  await page.getByRole('button', { name: 'New Code' }).first().click();
  if (fields.note) await dialog(page).getByLabel('Note').fill(fields.note);
  if (fields.limit !== undefined) await dialog(page).getByLabel('Device Limit').fill(fields.limit);
  if (fields.expires) await dialog(page).getByLabel('Expires').fill(fields.expires);
  await dialog(page).getByRole('button', { name: 'Add Code' }).click();
  const shown = page.locator('#new-code-text');
  await expect(shown).toHaveText(/^[0-9A-HJKMNP-TV-Z]{5}(-[0-9A-HJKMNP-TV-Z]{5}){3}$/);
  const code = (await shown.textContent())!;
  await dialog(page).getByRole('button', { name: 'Done' }).click();
  await expect(dialog(page)).toBeHidden();
  return code;
}

/** No control without a name for a screen reader, also where only its sign is drawn. */
export async function everythingIsNamed(page: Page) {
  const heard = await page.locator('body').ariaSnapshot();
  expect(heard.split('\n').filter((line) => /^\s*- (button|link|textbox|searchbox|combobox|switch|checkbox|spinbutton)( \[[^\]]*\])*:?$/.test(line))).toEqual([]);
}
