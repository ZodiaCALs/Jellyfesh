// One shape and one size for each kind of control on every page (docs/ui.md, "Buttons (v0.1.2)";
// docs/web.md, "The controls"): the walk opens every page, sheet, menu, pane and small window, on a
// computer and on a phone, and shapes.ts measures each control there: with words a capsule, with
// only an icon a circle, choices side by side a capsule track with a capsule inset evenly, each as
// high as its kind, and none in the browser's own look. Capsules and circles stay round at every
// Corners setting, too. The sources are the mock Subsonic server and a folder of generated songs;
// Pro comes from the test code (docs/web.md, "Building and testing").
//
// With JF_SHOTS=<folder>, it keeps a picture of every stop there, light and dark.

import { appendFileSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { type BrowserContextOptions, expect, type Locator, test } from '@playwright/test';
import { png, taggedWav } from '../mock/media.mjs';
import { TEST_CODE } from '../mock/procodes.mjs';
import { NEWCOMER, PASSWORD, SHOWN, SUBSONIC, USER, nav, openAlbum, openApp, openSourcesSettings, snapshot, sourceCard, waitPlaying } from './helpers';
import { audit } from './shapes';

const LIST = 'http://127.0.0.1:4650';
const SHOTS = process.env.JF_SHOTS;

const FORMS: Record<string, BrowserContextOptions> = {
  computer: { viewport: { width: 1440, height: 900 } },
  phone: { viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true },
};

let root: string;

test.beforeAll(async () => {
  root = mkdtempSync(join(tmpdir(), 'jf-controls-'));
  const folder = join(root, 'Music', 'Kite Weather');
  mkdirSync(folder, { recursive: true });
  const cover = png(300, [160, 200, 110], [40, 110, 90]);
  for (const [index, title] of ['Paper Kites', 'Window Rain', 'Copper Bells'].entries()) {
    writeFileSync(
      join(folder, `0${index + 1} ${title}.wav`),
      taggedWav(4, 349 + 60 * index, { title, artist: 'Paper Moth', album: 'Kite Weather', track: index + 1, year: 2026, cover }),
    );
  }
  const listed = await fetch(`${LIST}/__mock/pro-codes`, {
    method: 'POST',
    body: JSON.stringify({ codes: [TEST_CODE], check_at_launch: true, status: 200 }),
  });
  expect(listed.status).toBe(204);
});

test.afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

for (const [form, options] of Object.entries(FORMS)) {
  test(`every control is as its kind should be, on a ${form}`, async ({ browser }) => {
    test.setTimeout(SHOTS ? 900_000 : 300_000);
    const context = await browser.newContext(options);
    // The folder picker of browsers that keep no folders (Playwright cannot drive the native one).
    await context.addInitScript(() => {
      delete (window as unknown as { showDirectoryPicker?: unknown }).showDirectoryPicker;
    });
    // A step that finds nothing to press says so soon, not at the test's end.
    context.setDefaultTimeout(20_000);
    const page = await context.newPage();

    /** Measures what the page shows now; the walk goes on, whatever it finds. With JF_SHOTS, keeps a
     *  picture of it, light and dark. */
    async function look(name: string, corners = 1) {
      const { controls, problems } = await audit(page, { corners });
      expect.soft(controls, `${name}: the controls it shows`).toBeGreaterThan(0);
      expect.soft(problems, `${name}, on a ${form}`).toEqual([]);
      if (!SHOTS) return;
      if (problems.length > 0) appendFileSync(join(SHOTS, 'problems.txt'), `${form}, ${name}:\n  ${problems.join('\n  ')}\n`);
      for (const appearance of ['light', 'dark'] as const) {
        await page.evaluate((appearance) => (globalThis as any).jellyfesh.settings.update((d: any) => (d.appearance = appearance)), appearance);
        await page.waitForTimeout(500);
        await page.screenshot({ path: join(SHOTS, `${form}-${name}-${appearance}.png`), animations: 'disabled' });
      }
      await page.evaluate(() => (globalThis as any).jellyfesh.settings.update((d: any) => (d.appearance = 'light')));
    }

    /** Goes to a place as either layout's navigation does. */
    async function go(place: string) {
      await page.evaluate((place) => (globalThis as any).jellyfesh.nav.switchTab(place), place);
      await expect(page.locator(SHOWN)).toBeVisible();
    }

    async function openSettings(section: string): Promise<void> {
      await go('settings');
      await page.getByRole('tab', { name: section }).click();
      await expect(page.getByRole('tab', { name: section })).toHaveAttribute('aria-selected', 'true');
    }

    const sheet = (name: string | RegExp) => page.getByRole('dialog', { name });

    /** The menu that `button` opens, measured under `name`; then closed. */
    async function lookAtMenu(name: string, button: Locator) {
      await button.click();
      await expect(page.locator('[popover]:popover-open')).toBeVisible();
      await look(name);
      await page.evaluate(() => document.querySelector<HTMLElement>('[popover]:popover-open')?.hidePopover());
    }

    /** Chooses `entry` in the menu named `label`. */
    async function choose(label: string, entry: string) {
      await page.getByRole('button', { name: label, exact: true }).first().click();
      await page.getByRole('menuitem', { name: entry }).click();
    }

    await test.step('the guides and the pages before anything is set up', async () => {
      await page.goto('./?e2e&welcome&plugins');
      await expect(sheet('Welcome to Jellyfesh')).toBeVisible();
      await look('welcome');
      await sheet('Welcome to Jellyfesh').getByRole('button', { name: 'Continue' }).click();
      const plugins = sheet('Managing Plugins');
      for (let at = 1; at <= 5; at += 1) {
        await expect(plugins.getByRole('img', { name: `Page ${at} of 5` })).toBeVisible();
        await look(`plugin-guide-${at}`);
        await plugins.getByRole('button', { name: at < 5 ? 'Continue' : 'Done' }).click();
      }
      await openApp(page);
      await look('home-empty');
      for (const place of ['foryou', 'albums', 'songs', 'playlists', 'favourites', 'search', 'sources']) {
        await go(place);
        await look(`${place}-empty`);
      }
    });

    await test.step('signing in', async () => {
      await openSourcesSettings(page);
      const card = sourceCard(page, 'Subsonic');
      const signIn = card.getByRole('button', { name: 'Sign In', exact: true });
      await signIn.click();
      const allow = sheet('Allow Unofficial Plugins?');
      const signInSheet = sheet('Sign In to Subsonic');
      await expect(allow.or(signInSheet)).toBeVisible();
      if (await allow.isVisible()) {
        await look('unofficial-plugins');
        await allow.getByRole('button', { name: 'I Understand, Allow' }).click();
        await signIn.click();
      }
      await expect(signInSheet).toBeVisible();
      await look('sign-in-address');
      await signInSheet.getByLabel('Server Address').fill(SUBSONIC);
      await signInSheet.getByRole('button', { name: 'Continue' }).click();
      const withPassword = signInSheet.getByRole('button', { name: 'Sign In', exact: true });
      await expect(withPassword).toBeVisible();
      await look('sign-in-ways');
      await withPassword.click();
      await signInSheet.getByLabel('User Name').fill(USER);
      await signInSheet.getByLabel('Password').fill(PASSWORD);
      await look('sign-in-password');
      await signInSheet.getByRole('button', { name: 'Sign In', exact: true }).click();
      await expect(signInSheet.getByText(`Signed in as ${USER}.`)).toBeVisible();
      await look('sign-in-done');
      await signInSheet.getByRole('button', { name: 'Done' }).click();
      // A second account, for the list of accounts.
      await card.getByRole('button', { name: 'Add Account…' }).click();
      const adding = page.locator('dialog[open]');
      await adding.getByRole('button', { name: 'Continue' }).or(adding.getByRole('button', { name: 'Sign In', exact: true })).first().click();
      if (await adding.getByRole('button', { name: 'Sign In', exact: true }).isVisible() && (await adding.getByLabel('User Name').isHidden()))
        await adding.getByRole('button', { name: 'Sign In', exact: true }).click();
      await adding.getByLabel('User Name').fill(NEWCOMER);
      await adding.getByLabel('Password').fill(PASSWORD);
      await adding.getByRole('button', { name: 'Sign In', exact: true }).click();
      await expect(adding.getByText(`Signed in as ${NEWCOMER}.`)).toBeVisible();
      await adding.getByRole('button', { name: 'Done' }).click();
      await card.getByRole('button', { name: USER, exact: true }).click();
      await expect(card.getByText(`Signed in as ${USER}`)).toBeVisible();
      await look('settings-sources');
    });

    await test.step('the library’s pages, with their menus', async () => {
      await openSettings('Library');
      await look('settings-library-empty');
      const chooser = page.waitForEvent('filechooser');
      await page.getByRole('button', { name: 'Add Folder…' }).click();
      await (await chooser).setFiles(join(root, 'Music'));
      await expect.poll(() => page.evaluate(() => (globalThis as any).jellyfesh.library.stats.tracks), { timeout: 30_000 }).toBe(3);
      await look('settings-library');
      // Hearts and two playlists, as someone who has used the app for a while has them.
      await page.evaluate(() => {
        const app = (globalThis as any).jellyfesh;
        const songs = app.library.songs('title', false).map((item: any) => ({ plugin: 'library', item }));
        for (const song of songs.slice(0, 2)) app.collections.setFavorite(song, true);
        app.collections.addToPlaylist(app.collections.createPlaylist('Evening Drive'), songs);
        app.collections.createPlaylist('Rainy Mornings');
      });

      await go('home');
      await expect(page.getByRole('region', { name: 'Recently Added' }).first()).toBeVisible();
      await look('home');
      // The other layouts (ADR-0050): the top bar and the icon rail of wide windows, a compact Home.
      const layout = (part: object) =>
        page.evaluate((part) => (globalThis as any).jellyfesh.settings.update((d: any) => Object.assign(d, part)), part);
      await layout({ home_layout: 'compact' });
      await expect(page.getByRole('list', { name: 'Recently Added' })).toBeVisible();
      await look('home-compact');
      if (form === 'computer') {
        for (const navigation of ['top_bar', 'rail']) {
          await layout({ navigation });
          await look(navigation.replace('_', '-'));
        }
        await layout({ navigation: 'top_bar' });
        await page.setViewportSize({ width: 900, height: 900 });
        await look('top-bar-narrow');
        await page.setViewportSize(options.viewport!);
      }
      await layout({ navigation: 'sidebar', home_layout: 'shelves' });
      await go('foryou');
      await expect(page.getByRole('button', { name: 'Start Radio' })).toBeVisible();
      await look('foryou');
      await go('albums');
      await expect(page.getByRole('button', { name: 'Open Kite Weather' })).toBeVisible();
      await look('albums');
      await go('artists');
      await expect(page.getByRole('button', { name: 'Open Paper Moth' })).toBeVisible();
      await look('artists');
      await go('songs');
      await expect(page.getByRole('button', { name: 'Play Paper Kites' })).toBeVisible();
      await look('songs');
      await lookAtMenu('song-menu', page.getByRole('button', { name: 'More for Paper Kites' }));
      await go('favourites');
      await expect(page.getByRole('region', { name: 'Subsonic' })).toBeVisible();
      await look('favourites');
      await go('playlists');
      await expect(page.getByRole('region', { name: 'Subsonic' }).getByRole('button', { name: 'Open Evening Walk' })).toBeVisible();
      await look('playlists');
      await page.getByRole('button', { name: 'Open Evening Drive' }).click();
      await expect(page.getByRole('heading', { name: 'Evening Drive', level: 1 })).toBeVisible();
      await look('playlist');
      await lookAtMenu('playlist-menu', page.getByRole('button', { name: 'More for Evening Drive' }));
      await go('search');
      await page.getByRole('searchbox', { name: 'Search' }).fill('Lan');
      await expect(page.getByRole('button', { name: 'Play Lanterns' }).first()).toBeVisible();
      await look('search');
    });

    await test.step('a source’s pages', async () => {
      await go('sources');
      await look('sources');
      await page.getByRole('region', { name: 'Your Sources' }).getByRole('button', { name: /^Subsonic/ }).click();
      await expect(page.getByRole('region', { name: 'Recently Added' })).toBeVisible();
      await look('source');
      await lookAtMenu('accounts-menu', page.getByRole('button', { name: 'Accounts' }));
      await page.getByRole('button', { name: 'Browse' }).click();
      await expect(page.getByRole('button', { name: 'Open Albums' })).toBeVisible();
      await look('source-folders');
      await openAlbum(page, 'Subsonic', 'Slow Tide');
      await look('album');
      await lookAtMenu('album-menu', page.getByRole('button', { name: 'More for Slow Tide' }));
      await page.getByRole('button', { name: 'Glass Harbour' }).first().click();
      await expect(page.getByRole('heading', { name: 'Glass Harbour', level: 1 })).toBeVisible();
      await look('artist');
    });

    await test.step('the sheets a song and a playlist open', async () => {
      await openAlbum(page, 'Subsonic', 'Slow Tide');
      await choose('More for Lanterns', 'Add to Playlist…');
      await look('add-to-playlist');
      await sheet('Add to Playlist').getByRole('button', { name: 'New Playlist…' }).click();
      await expect(sheet('New Playlist')).toBeVisible();
      await look('new-playlist');
      await sheet('New Playlist').getByRole('button', { name: 'Cancel' }).click();
      await choose('More for Lanterns', 'Download');
      await expect(sheet('Download “Lanterns”')).toBeVisible();
      await look('download');
      await sheet('Download “Lanterns”').getByRole('button', { name: 'Cancel' }).click();
      await choose('More for Lanterns', 'Get Info');
      await expect(page.locator('dialog[open]')).toBeVisible();
      await look('get-info');
      await page.locator('dialog[open]').getByRole('button', { name: 'Close' }).click();

      await go('playlists');
      await page.getByRole('button', { name: 'Open Evening Drive' }).click();
      await choose('More for Evening Drive', 'Delete Playlist…');
      await look('delete-playlist');
      await sheet('Delete “Evening Drive”?').getByRole('button', { name: 'Cancel' }).click();
      // Pro is off: its sheet, then the code that turns it on.
      await choose('More for Evening Drive', 'Sort…');
      await expect(sheet('Jellyfesh Pro')).toBeVisible();
      await look('pro');
      await sheet('Jellyfesh Pro').getByRole('button', { name: 'Enter Code…' }).click();
      await sheet('Enter Code').getByLabel('Code').fill(TEST_CODE);
      await look('enter-code');
      await sheet('Enter Code').getByRole('button', { name: 'Activate' }).click();
      await expect(sheet('Enter Code')).toBeHidden();
      if (await page.locator('dialog[open]').isVisible()) await page.locator('dialog[open]').getByRole('button', { name: 'Close' }).click();
      await choose('More for Evening Drive', 'Sort…');
      await expect(sheet('Sort “Evening Drive”')).toBeVisible();
      await look('sort');
      await sheet('Sort “Evening Drive”').getByRole('button', { name: 'Close' }).click();

      // A CSV playlist: matched, then what came of it.
      await go('playlists');
      const csv = 'Track name,Artist name,Album\nLanterns,Glass Harbour,Slow Tide\nNo Such Song,Nobody,Nothing\n';
      await page.locator('input[type=file][accept*=".csv"]').setInputFiles({ name: 'Weekend.csv', mimeType: 'text/csv', buffer: Buffer.from(csv) });
      const imported = page.locator('dialog[open]');
      await expect(imported.getByRole('button', { name: 'Done' })).toBeVisible({ timeout: 60_000 });
      await look('csv-import');
      await imported.getByRole('button', { name: 'Done' }).click();
    });

    await test.step('Settings, section by section', async () => {
      for (const section of ['Appearance', 'Playback', 'Library', 'Downloads', 'Sources', 'Extensions', 'About']) {
        await openSettings(section);
        await look(`settings-${section.toLowerCase()}`);
      }
      await openSettings('Downloads');
      await page.getByRole('button', { name: 'Edit as Text' }).click();
      await look('settings-downloads-text');
      await lookAtMenu('name-part-menu', page.getByRole('list', { name: 'Name Parts' }).getByRole('button', { name: 'Album Artist' }));
      await openSettings('Extensions');
      await page.getByRole('button', { name: 'Remove Code…' }).click();
      await look('remove-code');
      await sheet('Remove the Code?').getByRole('button', { name: 'Cancel' }).click();
      // Every plugin's settings.
      for (const section of ['Sources', 'Extensions']) {
        await openSettings(section);
        for (const card of await page.locator('li.source', { has: page.getByRole('button', { name: 'Settings', exact: true }) }).all()) {
          const name = (await card.getByRole('heading').first().textContent())!.trim();
          await card.getByRole('button', { name: 'Settings', exact: true }).click();
          await expect(page.locator('dialog[open]')).toBeVisible();
          const others = page.locator('dialog[open] summary');
          if (await others.count()) await others.click();
          await look(`plugin-${name.toLowerCase().replace(/[^a-z0-9]+/g, '-')}`);
          await page.locator('dialog[open]').getByRole('button', { name: 'Close' }).click();
          await expect(page.locator('dialog[open]')).toHaveCount(0);
        }
      }
    });

    await test.step('capsules and circles stay round at every Corners setting', async () => {
      const corners = async (key: 'Home' | 'End', scale: number) => {
        await openSettings('Extensions');
        await sourceCard(page, 'Customize').getByRole('button', { name: 'Settings', exact: true }).click();
        const slider = sheet('Customize').getByLabel('Corners');
        await slider.focus();
        await page.keyboard.press(key);
        await expect.poll(() => page.evaluate(() => (globalThis as any).jellyfesh.look.value.corner_scale)).toBe(scale);
        await look(`corners-${scale}-customize`, scale);
        await sheet('Customize').getByRole('button', { name: 'Keep' }).click();
        await expect(sheet('Customize')).toBeHidden();
        await go('home');
        await look(`corners-${scale}-home`, scale);
        await openAlbum(page, 'Subsonic', 'Slow Tide');
        await look(`corners-${scale}-album`, scale);
        await openSettings('Appearance');
        await look(`corners-${scale}-settings`, scale);
      };
      await corners('Home', 0);
      await corners('End', 2);
      await openSettings('Extensions');
      await sourceCard(page, 'Customize').getByRole('switch', { name: 'Enabled' }).uncheck();
      await expect.poll(() => page.evaluate(() => (globalThis as any).jellyfesh.look.value.corner_scale)).toBe(1);
    });

    await test.step('the players: the bar or the capsule, their menus, and Now Playing', async () => {
      await openAlbum(page, 'Subsonic', 'Slow Tide');
      await page.getByRole('button', { name: 'Play Morning Harbour' }).click();
      await waitPlaying(page, 'Morning Harbour');
      await page.evaluate(() => (globalThis as any).jellyfesh.player.pause());
      await look('player');
      const playing = page.getByRole('region', { name: 'Now Playing' });
      if (form === 'computer') {
        await lookAtMenu('quality-menu', playing.locator('button.badge'));
        await lookAtMenu('player-menu', playing.getByRole('button', { name: 'More', exact: true }));
        // A narrower window: the volume in its button.
        await page.setViewportSize({ width: 1000, height: 900 });
        await playing.getByRole('button', { name: 'Volume', exact: true }).click();
        await look('player-narrow');
        await page.keyboard.press('Escape');
        await page.setViewportSize(options.viewport!);
      }
      await page.evaluate(() => ((globalThis as any).jellyfesh.player.problem = 'The server did not answer.'));
      await look('problem');
      await page.evaluate(() => ((globalThis as any).jellyfesh.player.problem = null));

      await page.getByRole('button', { name: 'Open Now Playing' }).click();
      const stage = sheet('Now Playing');
      await expect(stage).toBeVisible();
      await look('stage');
      const views = stage.getByRole('toolbar', { name: 'Now Playing views' });
      for (const pane of ['Lyrics', 'Queue', 'Info']) {
        await views.getByRole('button', { name: pane, exact: true }).click();
        await look(`stage-${pane.toLowerCase()}`);
      }
      await views.getByRole('button', { name: 'Queue', exact: true }).click();
      await stage.getByRole('button', { name: 'Clear Queue' }).click();
      await look('clear-queue');
      await sheet('Clear the Queue?').getByRole('button', { name: 'Cancel' }).click();
      await lookAtMenu('stage-menu', stage.getByRole('button', { name: 'More', exact: true }));
      // Vinyl, and a song without lyrics. (On a phone the artwork, and with it Vinyl, shows while no pane is open: an
      // open one's own button closes it.)
      const artworkFrom = async (pane: string) => {
        if (form === 'phone') await views.getByRole('button', { name: pane, exact: true }).click();
      };
      await artworkFrom('Queue');
      await stage.getByRole('button', { name: 'Vinyl' }).click();
      await page.evaluate(() => (globalThis as any).jellyfesh.player.next());
      await expect.poll(async () => (await snapshot(page)).title).toBe('Rope and Mast');
      await views.getByRole('button', { name: 'Lyrics', exact: true }).click();
      await look('stage-vinyl');
      await artworkFrom('Lyrics');
      await stage.getByRole('button', { name: 'Vinyl' }).click();
      await stage.getByRole('button', { name: 'Back to Library' }).click();
      await expect(stage).toBeHidden();
    });

    if (form === 'computer') {
      await test.step('the mini player and Desktop Lyrics', async () => {
        const opened = page.context().waitForEvent('page');
        await page.getByRole('region', { name: 'Now Playing' }).getByRole('button', { name: 'Open Mini Player' }).click();
        const mini = await opened;
        await expect(mini.getByRole('button', { name: 'Next' })).toBeVisible();
        for (const layout of ['cover', 'bar', 'card']) {
          await page.evaluate((layout) => (globalThis as any).jellyfesh.settings.update((d: any) => (d.mini_player.layout = layout)), layout);
          await look(`with-mini-player-${layout}`);
        }
        await mini.locator('.title').click({ button: 'right' });
        await expect(mini.getByRole('menu')).toBeVisible();
        await look('with-mini-player-menu');
        await mini.keyboard.press('Escape');
        await mini.getByRole('button', { name: 'Close Mini Player' }).click();
        await openSettings('Appearance');
        const lyrics = page.context().waitForEvent('page');
        await page.getByRole('switch', { name: 'Desktop Lyrics' }).check();
        const small = await lyrics;
        await expect(small.getByRole('button', { name: 'Close Desktop Lyrics' })).toBeVisible();
        await look('with-desktop-lyrics');
        if (SHOTS) await small.screenshot({ path: join(SHOTS, 'desktop-lyrics-light.png') });
        await small.getByRole('button', { name: 'Close Desktop Lyrics' }).click();
      });
    }
    await context.close();
  });
}
