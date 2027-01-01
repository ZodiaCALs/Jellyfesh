// The plugin guide (ADR-0048; docs/ui.md, "Plugin Guide"): Managing Plugins opens once, when the welcome
// guide closes (test runs keep it shut unless the address asks for it with &plugins), and with Plugin
// Guide… in Settings. Five pages, turned with Continue, Back and the arrow keys; their controls are
// Settings' own and do the same; a sign-in or a warning opened there comes back to the page it came from.
//
// With JF_SHOTS=<folder>, it keeps a picture of every page there: a computer, a tablet and a phone, light
// and dark.

import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { expect, type Page, test } from '@playwright/test';
import { PASSWORD, SHOWN, SUBSONIC, USER, nav, openApp, openSourcesSettings, sourceCard } from './helpers';
import { audit } from './shapes';

const SHOTS = process.env.JF_SHOTS;
const TITLES = ['What Plugins Are', 'Add a Source', 'Unofficial Plugins', 'Turn On, Update and Uninstall', 'Install from a File'];

let dir: string;
let file: string;

test.beforeAll(async ({ request }) => {
  const response = await request.get('plugins/org.jellyfesh.subsonic.jfpkg');
  expect(response.ok()).toBe(true);
  dir = mkdtempSync(join(tmpdir(), 'jf-guide-'));
  file = join(dir, 'subsonic.jfpkg');
  writeFileSync(file, await response.body());
});

test.afterAll(() => {
  rmSync(dir, { recursive: true, force: true });
});

const guide = (page: Page) => page.getByRole('dialog', { name: 'Managing Plugins' });
const press = (page: Page, name: string) => guide(page).getByRole('button', { name, exact: true }).click();
const seen = (page: Page) => page.evaluate(() => JSON.parse(localStorage.getItem('jf.settings') ?? '{}').plugin_guide_seen ?? false);
/** The page the guide shows, and what its dots say. */
async function shows(page: Page, at: number) {
  await expect(guide(page).getByRole('heading', { level: 3 })).toHaveText(TITLES[at]);
  await expect(guide(page).getByRole('img', { name: `Page ${at + 1} of 5` })).toBeVisible();
}
const change = (page: Page, part: object) =>
  page.evaluate((part) => (globalThis as any).jellyfesh.settings.update((d: any) => Object.assign(d, part)), part);

/** The test build's packages are unsigned, so no service is offered in Add a Source and every plugin is
 *  off: gives Jellyfesh's own plugins the mark a released build's packages have, which turns them on. */
async function asReleased(page: Page) {
  await page.evaluate(() => {
    const { sources } = (globalThis as any).jellyfesh;
    for (const plugin of sources.host.plugins) {
      if (!plugin.id.startsWith('org.jellyfesh.')) continue;
      Object.defineProperty(plugin, 'official', { get: () => true });
      plugin.state.enabled = true;
    }
    sources.refresh();
  });
}

test('it opens once, when the welcome guide closes', async ({ page }) => {
  await page.goto('./?e2e&welcome&plugins');
  const welcome = page.getByRole('dialog', { name: 'Welcome to Jellyfesh' });
  await expect(welcome).toBeVisible();
  await expect(guide(page)).toHaveCount(0);
  await welcome.getByRole('button', { name: 'Continue' }).click();
  await expect(guide(page)).toBeVisible();
  await expect(welcome).toHaveCount(0);
  await shows(page, 0);
  expect(await seen(page)).toBe(false);
  await press(page, 'Skip');
  await expect(guide(page)).toHaveCount(0);
  expect(await seen(page)).toBe(true);

  await page.reload();
  await expect(page.getByRole('heading', { name: 'Home', level: 1 })).toBeVisible();
  await page.waitForTimeout(300);
  await expect(page.locator('dialog[open]')).toHaveCount(0);
});

test('Continue, Back and the arrow keys turn its pages; Done, Esc and a click outside close it', async ({ page }) => {
  await page.goto('./?e2e&plugins');
  await shows(page, 0);
  await expect(guide(page).getByRole('button', { name: 'Back', exact: true })).toHaveCount(0);
  await press(page, 'Continue');
  await shows(page, 1);
  await press(page, 'Continue');
  await shows(page, 2);
  await press(page, 'Back');
  await shows(page, 1);
  await page.keyboard.press('ArrowLeft');
  await shows(page, 0);
  await page.keyboard.press('ArrowLeft');
  await shows(page, 0);
  for (const at of [1, 2, 3, 4]) {
    await page.keyboard.press('ArrowRight');
    await shows(page, at);
  }
  await page.keyboard.press('ArrowRight');
  await shows(page, 4);
  // The last page has Done for Continue, and nothing left to skip.
  await expect(guide(page).getByRole('button', { name: 'Skip' })).toHaveCount(0);
  await expect(guide(page).getByRole('button', { name: 'Continue' })).toHaveCount(0);
  await press(page, 'Done');
  await expect(guide(page)).toHaveCount(0);
  expect(await seen(page)).toBe(true);

  // Plugin Guide… opens it again at its first page, from Settings › Sources, Extensions and About.
  for (const section of ['Sources', 'Extensions', 'About']) {
    await nav(page, 'Settings').click();
    await page.getByRole('tab', { name: section }).click();
    await page.getByRole('button', { name: 'Plugin Guide…' }).click();
    await shows(page, 0);
    if (section === 'About') await page.mouse.click(4, 400);
    else await page.keyboard.press('Escape');
    await expect(guide(page)).toHaveCount(0);
  }
  expect(await seen(page)).toBe(true);
});

test('its controls are Settings’ own, and a sign-in or a warning comes back to it', async ({ page }) => {
  await page.goto('./?e2e&plugins');
  await shows(page, 0);
  await asReleased(page);
  // Unofficial plugins: the switch and its warning, the first time.
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('ArrowRight');
  const allow = guide(page).getByRole('switch', { name: 'Allow Unofficial Plugins' });
  const warning = page.getByRole('dialog', { name: 'Allow Unofficial Plugins?' });
  await allow.click();
  await expect(warning).toBeVisible();
  // The warning's keys are its own: the page behind stays.
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('Escape');
  await expect(warning).toHaveCount(0);
  await shows(page, 2);
  await expect(allow).not.toBeChecked();
  await allow.click();
  await warning.getByRole('button', { name: 'I Understand, Allow' }).click();
  await expect(allow).toBeChecked();
  await shows(page, 2);

  // A source: the services of Add a Source, the sign-in over the guide, and back.
  await press(page, 'Back');
  const service = guide(page).getByRole('region', { name: 'Add a Source' }).getByRole('button', { name: /^Subsonic/ });
  await service.click();
  const signIn = page.getByRole('dialog', { name: 'Connect to Subsonic' });
  await signIn.getByLabel('Server Address').fill(SUBSONIC);
  await page.keyboard.press('ArrowLeft');
  await signIn.getByRole('button', { name: 'Continue' }).click();
  await signIn.getByRole('button', { name: 'Sign In', exact: true }).click();
  await signIn.getByLabel('User Name').fill(USER);
  await signIn.getByLabel('Password').fill(PASSWORD);
  await signIn.getByRole('button', { name: 'Sign In', exact: true }).click();
  await signIn.getByRole('button', { name: 'Done' }).click();
  await expect(signIn).toHaveCount(0);
  await shows(page, 1);
  await expect(service).toContainText(`Signed in as ${USER}`);

  // The installed plugins, sources first; off here is off in Settings.
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('ArrowRight');
  await shows(page, 3);
  const rows = guide(page).getByRole('listitem');
  const names = (await rows.locator('.name').allTextContents()).map((text) => text.trim().split(/\s{2,}|Official|Community/)[0].trim());
  expect(names).toEqual(expect.arrayContaining(['Subsonic', 'Jellyfin', 'AI Lyrics', 'Customize']));
  expect(names.indexOf('Jellyfin')).toBeLessThan(names.indexOf('AI Lyrics'));
  expect(names.indexOf('Subsonic')).toBeLessThan(names.indexOf('Customize'));
  const jellyfin = rows.filter({ hasText: 'Jellyfin' });
  await expect(jellyfin.getByText('Official', { exact: true })).toBeVisible();
  await expect(rows.filter({ hasText: 'QQ Music' }).getByText('Community · unofficial')).toBeVisible();
  const enabled = jellyfin.getByRole('switch', { name: 'Enabled' });
  await expect(enabled).toHaveAccessibleDescription(/^Jellyfin/);
  await enabled.uncheck();

  // A file: what came of it stands in the guide.
  await page.keyboard.press('ArrowRight');
  const bogus = join(dir, 'not-a-plugin.jfpkg');
  writeFileSync(bogus, 'this is not a zip file');
  for (const [path, says] of [
    [bogus, /^Could not install not-a-plugin\.jfpkg: This is not a Jellyfesh plugin package/],
    [file, /^Installed Subsonic$/],
  ] as const) {
    const chooser = page.waitForEvent('filechooser');
    await guide(page).getByRole('button', { name: 'Install from File…' }).click();
    await (await chooser).setFiles(path);
    await expect(guide(page).getByText(says)).toBeVisible({ timeout: 30_000 });
  }
  await shows(page, 4);
  await press(page, 'Done');

  await openSourcesSettings(page);
  await expect(sourceCard(page, 'Jellyfin').getByRole('switch', { name: 'Enabled' })).not.toBeChecked();
  await expect(page.getByRole('switch', { name: 'Allow Unofficial Plugins' })).toBeChecked();
  await expect(sourceCard(page, 'Subsonic').getByText(`Signed in as ${USER}`)).toBeVisible();
});

const FORMS = {
  computer: { viewport: { width: 1280, height: 800 } },
  tablet: { viewport: { width: 834, height: 1112 }, hasTouch: true },
  phone: { viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true },
  // The narrowest window a browser has, and a low one.
  narrow: { viewport: { width: 320, height: 568 }, hasTouch: true, isMobile: true },
  low: { viewport: { width: 1024, height: 480 } },
} as const;

for (const [form, options] of Object.entries(FORMS)) {
  test(`on a ${form} its buttons stay where they are, nothing is cut, and every control is as its kind should be`, async ({ browser }) => {
    const context = await browser.newContext(options);
    const page = await context.newPage();
    await openApp(page);
    await asReleased(page);
    await page.evaluate(() => (globalThis as any).jellyfesh.nav.openSettings('about'));
    const cases: [name: string, language: string, text: number][] = [
      ['', 'en', 1],
      ['large', 'en', 1.3],
      ['ja', 'ja', 1],
      ['ja-large', 'ja', 1.3],
      ['zh-hans', 'zh-Hans', 1],
      ['zh-hant', 'zh-Hant', 1],
    ];
    for (const [name, language, text] of cases) {
      await change(page, { language });
      const open = page.locator(SHOWN).getByRole('button', { name: /^(Plugin Guide…|プラグインガイド…|插件指南…|外掛指南…)$/ });
      await expect(open).toHaveText({ en: 'Plugin Guide…', ja: 'プラグインガイド…', 'zh-Hans': '插件指南…', 'zh-Hant': '外掛指南…' }[language]!);
      // Text this large, as Customize gives it.
      await page.evaluate((text) => {
        const app = (globalThis as any).jellyfesh;
        if (text === 1) app.look.resolve();
        else app.look.set(JSON.parse(app.jf.resolve_look(JSON.stringify({ text_scale: text }), 'org.example.large')));
      }, text);
      await open.click();
      const sheet = page.locator('dialog[open]');
      await expect(sheet.locator('.guide')).toBeVisible();
      await page.waitForTimeout(350);
      const foot = (await sheet.locator('footer').boundingBox())!;
      for (let at = 0; at < TITLES.length; at += 1) {
        const where = `${form}${name && `, ${name}`}, page ${at + 1}`;
        const measured = await sheet.evaluate((sheet) => {
          const frame = sheet.getBoundingClientRect();
          const inside = (element: Element) => {
            const box = element.getBoundingClientRect();
            return box.left >= frame.left && box.right <= frame.right && box.bottom <= frame.bottom && box.top >= frame.top;
          };
          const pieces = [...sheet.querySelectorAll('footer > *, footer button')].filter((piece) => !piece.matches('.sr-only'));
          const boxes = [...sheet.querySelectorAll('footer button, footer .dots')].map((piece) => piece.getBoundingClientRect());
          const page = sheet.querySelector('.page')!;
          return {
            outside: pieces.filter((piece) => !inside(piece)).map((piece) => piece.textContent),
            overlap: boxes.some((a, i) => boxes.some((b, j) => i < j && a.left < b.right - 0.5 && b.left < a.right - 0.5 && a.top < b.bottom - 0.5 && b.top < a.bottom - 0.5)),
            sideways: page.scrollWidth - page.clientWidth,
            window: document.documentElement.scrollWidth - innerWidth,
          };
        });
        expect(measured, where).toEqual({ outside: [], overlap: false, sideways: 0, window: 0 });
        // The foot does not move from page to page.
        expect(Math.abs((await sheet.locator('footer').boundingBox())!.y - foot.y), where).toBeLessThan(1);
        const { problems } = await audit(page);
        expect(problems, where).toEqual([]);
        if (SHOTS && (name === '' || form === 'phone' || form === 'narrow')) {
          const picture = (appearance: string) =>
            page.screenshot({ path: join(SHOTS, `plugin-guide-${form}${name && `-${name}`}-${at + 1}-${appearance}.png`) });
          await picture('light');
          if (name === '') {
            await change(page, { appearance: 'dark' });
            await page.waitForTimeout(450);
            await picture('dark');
            await change(page, { appearance: 'light' });
          }
        }
        if (at < TITLES.length - 1) await page.keyboard.press('ArrowRight');
      }
      await page.keyboard.press('Escape');
      await expect(sheet).toHaveCount(0);
    }
    await context.close();
  });
}
