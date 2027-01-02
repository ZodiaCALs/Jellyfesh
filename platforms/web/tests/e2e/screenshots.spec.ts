// The reference screenshots in docs/screenshots/web/ (ADR-0023 §5: every reference page, light and
// dark, desktop and phone), the v0.0.10 screens the website shows (For You, a CSV import, a
// source's accounts, Download in an album's menu, the Blurred Cover backdrop and AI Sorting),
// v0.1.0's (Allow Unofficial Plugins' one warning, Radio's queue, Settings › Downloads' File Names,
// Sign In with QR Code and the Pro sheet), v0.1.1's (the welcome guide, the Download sheet and
// Now Playing with Vinyl) and v0.1.2's (the opening animation, the plugin guide, the top bar with
// Compact Home, the icon rail, the mini player's layouts, the shortcut keys in Customize and Sign In
// This Device) and v0.2.0's (the lyrics' menu beside the lyrics, signing in to an account, and Your
// Account), taken from the app running against the mock servers and a generated
// music folder (invented names, generated tones and gradient covers): every file name ends in
// -mock-server.png, and the website captions the ones it shows as sample music or sample data.
// Only with JF_SCREENSHOTS=1:
//
//   JF_SCREENSHOTS=1 npx playwright test screenshots --trace off
//
// then `python3 tools/release/build_site.py --page-shots` makes the home page's pictures from them.
//
// * The player is stopped at the same moment in every run (paused, then sought), so nothing that
//   moves while a song plays differs from one run to the next.
// * AI Sorting needs Jellyfesh Pro. Its case enters the test code that sorting.spec.ts uses, which
//   the mock code list lists (tests/mock/procodes.mjs, signed with the test seed); a build accepts
//   that list only when its WebAssembly was made with the test key's public key and the mock's
//   address, as .github/workflows/web.yml builds it for the tests:
//
//     JF_LICENCE_PUBLIC_KEYS=3:ea4a6c63e29c520abef5507b132ec5f9954776aebebe7b92421eea691446d22c \
//     JF_PRO_CODES_URL=http://127.0.0.1:4650/pro-codes/pro-codes.json npm run build
//
//   It waits for the "Jellyfesh Pro is on." notice to go before it shoots, and it runs last but for
//   Vinyl, the shortcut keys and Sign In This Device, which need Pro, so Pro and the playlist it sorts
//   show in no other screenshot.
// * This build's plugins are unsigned, so every one of them counts as unofficial and shows the
//   Community · unofficial badge where the releases, signed, show Official. The v0.1.0 pictures keep
//   those badges out of sight: Allow Unofficial Plugins is shot at the end of Settings › Sources,
//   below the official plugins, the QR code from the Jellyfin server's own page, and Pro from the Pro
//   sheet over a playlist rather than from Settings › Extensions.

import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { type Browser, type BrowserContext, expect, type Page, test } from '@playwright/test';
import { png, taggedWav } from '../mock/media.mjs';
import { phone, ProAccounts } from '../mock/proaccounts.mjs';
import { PRO_SERVER, TEST_CODE } from '../mock/procodes.mjs';
import {
  JELLYFIN,
  NEWCOMER,
  nav,
  openAlbum,
  openApp,
  openSignIn,
  openSourcesSettings,
  PASSWORD,
  signInSubsonic,
  sourceCard,
  USER,
  waitPlaying,
} from './helpers';

test.skip(!process.env.JF_SCREENSHOTS, 'screenshots only with JF_SCREENSHOTS=1');
test.describe.configure({ mode: 'serial' });

/**
 * The mock Jellyfin server under a name, as the person's devices know a server on their network:
 * Sign In with QR Code leaves the QR code out for 127.0.0.1, which no phone could open. This
 * browser maps the name to the mock server, as sign-in.spec.ts does, and Jellyfin is signed in to
 * at that name throughout, so that Add Account… shows the QR code without changing the address.
 */
const NAMED_JELLYFIN = 'http://jellyfin.test:4620';
test.use({
  launchOptions: {
    args: ['--autoplay-policy=no-user-gesture-required', '--host-resolver-rules=MAP jellyfin.test 127.0.0.1'],
    executablePath: process.env.JF_CHROMIUM || undefined,
  },
});

const OUT = fileURLToPath(new URL('../../../../docs/screenshots/web/', import.meta.url));
const DESKTOP = { width: 1280, height: 800 };
/** Tall enough for Settings' Appearance down to the Now Playing backdrops (v0.1.1's Glass Style
 * made it longer). */
const DESKTOP_TALL = { width: 1280, height: 1560 };
/** Tall enough for the whole Download sheet, its buttons included. */
const DESKTOP_SHEET = { width: 1280, height: 920 };
const PHONE = { width: 390, height: 844 };
const FORMS = { desktop: DESKTOP, phone: PHONE } as const;
type Form = keyof typeof FORMS;
const APPEARANCES = ['light', 'dark'] as const;

const SUBSONIC_ID = 'org.jellyfesh.subsonic';

interface FolderSong {
  path: string;
  title: string;
  artist: string;
  album: string | null;
  track: number | null;
  hz: number;
  cover: number[][];
  /** A lyrics file beside the song (LRC). */
  lyrics?: string;
}

/**
 * The generated music folder (invented names): three albums with covers and singles of their own.
 * Paper Moth and Lumen Drift have three things each besides the song played, so For You has a
 * Because You Played shelf for them; titles in Japanese, Korean and Chinese and Salt Lamp's English
 * lyrics give AI Sorting its Language groups. The files have ASCII names: under a POSIX locale,
 * Chromium cannot read an uploaded file whose name is in another script.
 */
const FOLDER_SONGS: FolderSong[] = [
  { path: 'Quiet Reef/01 Driftwood Radio.wav', title: 'Driftwood Radio', artist: 'Paper Moth', album: 'Quiet Reef', track: 1, hz: 392, cover: [[64, 140, 150], [30, 50, 110]] },
  {
    path: 'Quiet Reef/02 Salt Lamp.wav',
    title: 'Salt Lamp',
    artist: 'Paper Moth',
    album: 'Quiet Reef',
    track: 2,
    hz: 440,
    cover: [[64, 140, 150], [30, 50, 110]],
    lyrics: [
      '[00:00.40]A salt lamp glowing on the window sill',
      '[00:01.20]The kettle hums and all the rooms are still',
      '[00:02.00]I keep the light on till the morning comes',
      '[00:02.80]And count the boats returning one by one',
    ].join('\n'),
  },
  { path: 'Quiet Reef/03 Low Clouds.wav', title: 'Low Clouds', artist: 'Paper Moth', album: 'Quiet Reef', track: 3, hz: 494, cover: [[64, 140, 150], [30, 50, 110]] },
  { path: 'Neon Fjord/01 Night Kiosk.wav', title: 'Night Kiosk', artist: 'Lumen Drift', album: 'Neon Fjord', track: 1, hz: 523, cover: [[200, 90, 150], [60, 40, 120]] },
  { path: 'Neon Fjord/02 Glass Orchard.wav', title: 'Glass Orchard', artist: 'Lumen Drift', album: 'Neon Fjord', track: 2, hz: 587, cover: [[200, 90, 150], [60, 40, 120]] },
  { path: 'Singles/Morning Static.wav', title: 'Morning Static', artist: 'Ora Vale', album: null, track: null, hz: 659, cover: [[230, 170, 90], [150, 60, 70]] },
  { path: 'Kite Weather/01 Paper Kites.wav', title: 'Paper Kites', artist: 'Paper Moth', album: 'Kite Weather', track: 1, hz: 349, cover: [[160, 200, 110], [40, 110, 90]] },
  { path: 'Kite Weather/02 Window Rain.wav', title: 'Window Rain', artist: 'Paper Moth', album: 'Kite Weather', track: 2, hz: 415, cover: [[160, 200, 110], [40, 110, 90]] },
  { path: 'Singles/Copper Bells.wav', title: 'Copper Bells', artist: 'Paper Moth', album: null, track: null, hz: 466, cover: [[120, 180, 240], [80, 60, 160]] },
  { path: 'Singles/Yoru no Kanransha.wav', title: '夜の観覧車', artist: 'Lumen Drift', album: null, track: null, hz: 554, cover: [[210, 80, 90], [70, 30, 80]] },
  { path: 'Singles/Saebyeok Jeongnyujang.wav', title: '새벽 정류장', artist: 'Lumen Drift', album: null, track: null, hz: 622, cover: [[250, 170, 140], [130, 70, 150]] },
  { path: 'Singles/Yuhou de Chezhan.wav', title: '雨后的车站', artist: 'Ora Vale', album: null, track: null, hz: 698, cover: [[110, 150, 200], [40, 100, 110]] },
];

let context: BrowserContext;
let page: Page;
let root: string;

type Backdrop = 'artwork' | 'blurred_cover' | 'misty';

async function setLook(appearance: 'light' | 'dark', style: Backdrop = 'artwork', language: string | null = null, on: Page = page) {
  await on.evaluate(
    ({ appearance, style, language }) =>
      (globalThis as any).jellyfesh.settings.update((d: any) => {
        d.appearance = appearance;
        d.style = style;
        d.language = language;
      }),
    { appearance, style, language },
  );
  await on.waitForTimeout(700);
}

/** Goes to a place (Home, Albums, … Settings) the way either layout's navigation does. */
async function go(tab: string) {
  await page.evaluate((tab) => (globalThis as any).jellyfesh.nav.switchTab(tab), tab);
  await page.waitForTimeout(300);
}

/**
 * Plays Morning Harbour and holds it 4.5 s in, on the second lyric line with its third word being
 * sung: paused first, then sought, so every run stops at the same moment.
 */
async function holdOnLyrics(on: Page = page) {
  await openAlbum(on, 'Subsonic', 'Slow Tide');
  await on.getByRole('button', { name: 'Play Morning Harbour' }).click();
  await waitPlaying(on, 'Morning Harbour');
  await on.evaluate(() => (globalThis as any).jellyfesh.player.pause());
  await on.evaluate(() => (globalThis as any).jellyfesh.player.seek(4500));
  await expect.poll(() => on.evaluate(() => Math.abs((globalThis as any).jellyfesh.player.positionMs - 4500) < 50)).toBe(true);
  await on.waitForTimeout(500);
}

/** The mock Subsonic server's page in Sources. */
async function openSubsonicPage() {
  await go('sources');
  await page.getByRole('region', { name: 'Your Sources' }).getByRole('button', { name: /^Subsonic/ }).click();
  await expect(page.getByRole('heading', { name: 'Subsonic', level: 1 })).toBeVisible();
  await expect(page.getByRole('region', { name: 'Recently Added' })).toBeVisible();
}

/** Closes an open popover menu (Escape would also go back a page). */
async function closeMenu() {
  await page.evaluate(() => document.querySelector<HTMLElement>('[popover]:popover-open')?.hidePopover());
  await page.waitForTimeout(200);
}

/** Shows the page from its top (a sheet or a menu may have handed the focus back lower down). */
async function toTop() {
  await page.evaluate(() => document.getElementById('main')?.scrollTo(0, 0));
  await page.waitForTimeout(200);
}

/** Takes a screenshot, with the pointer parked where it hovers nothing unless `hovering`. */
async function shot(name: string, hovering = false, on: Page = page) {
  if (!hovering) {
    const size = on.viewportSize()!;
    await on.mouse.move(size.width - 1, 1);
  }
  await on.waitForTimeout(400);
  await on.screenshot({ path: `${OUT}${name}-mock-server.png` });
}

/** Quick Connect with the mock Jellyfin server at its name: the app shows a code, the "person"
 * approves it on the mock server (helpers.ts's signInJellyfinQuickConnect, at NAMED_JELLYFIN). */
async function signInJellyfinByName() {
  const sheet = await openSignIn(page, 'Jellyfin');
  await sheet.getByLabel('Server Address').fill(NAMED_JELLYFIN);
  await sheet.getByRole('button', { name: 'Continue' }).click();
  await sheet.getByRole('button', { name: 'Sign In with QR Code' }).click();
  const code = sheet.locator('.code');
  await expect(code).toHaveText(/^\d{3} ?\d{3}$/);
  const digits = (await code.textContent())!.replace(/\s/g, '');
  const approved = await page.request.post(`${JELLYFIN}/__mock/approve`, { data: { Code: digits } });
  expect(approved.status()).toBe(204);
  await expect(sheet.getByText(`Signed in as ${USER}.`)).toBeVisible({ timeout: 30_000 });
  await sheet.getByRole('button', { name: 'Done' }).click();
}

/**
 * The welcome guide (v0.1.1, ADR-0042) as the first visit opens it, over Home before anything is
 * set up. Test runs keep it shut unless the address asks for it (&welcome); Continue closes it for
 * good, so it shows in no other screenshot.
 */
async function shootWelcome() {
  await page.goto('./?e2e&welcome');
  const guide = page.getByRole('dialog', { name: 'Welcome to Jellyfesh' });
  await expect(guide.getByText(/^Everything but Jellyfesh Pro:/)).toBeVisible();
  for (const appearance of APPEARANCES) {
    await setLook(appearance);
    await shot(`welcome-${appearance}-desktop`);
  }
  await setLook('light');
  await guide.getByRole('button', { name: 'Continue' }).click();
  await expect(guide).toBeHidden();
}

/** The opening animation (v0.1.2, ADR-0047) one second in, the icon drawn: its clock stands still. */
async function shootOpening() {
  const second = await context.newPage();
  await second.addInitScript(() => {
    const wait = window.setTimeout;
    // Its own two: when it begins to go, and when it is gone.
    window.setTimeout = ((act: () => void, ms?: number, ...rest: unknown[]) => (ms === 1240 || ms === 1500 ? 0 : wait(act, ms, ...rest))) as typeof setTimeout;
  });
  for (const colorScheme of APPEARANCES) {
    await second.emulateMedia({ colorScheme });
    await second.goto('./?e2e&opening');
    const cover = second.locator('body > .opening');
    await expect(cover).toBeVisible();
    await cover.evaluate((element) => {
      for (const animation of element.getAnimations({ subtree: true })) {
        animation.pause();
        animation.currentTime = 1000;
      }
    });
    await shot(`opening-${colorScheme}-desktop`, false, second);
  }
  await second.close();
}

/**
 * The plugin guide (v0.1.2, ADR-0048), which opens once after the welcome guide: its first page, and the one
 * that lists the services. That one is as a release has it, whose packages are signed: this build's are not,
 * so none of its plugins would count as official or be on. In a browser profile of its own, for that reason.
 */
async function shootPluginGuide(browser: Browser) {
  const own = await browser.newContext({ viewport: DESKTOP, deviceScaleFactor: 1 });
  const first = await own.newPage();
  await first.goto('./?e2e&plugins');
  const guide = first.getByRole('dialog', { name: 'Managing Plugins' });
  await expect(guide.getByRole('heading', { name: 'What Plugins Are' })).toBeVisible();
  for (const appearance of APPEARANCES) {
    await setLook(appearance, 'artwork', null, first);
    await shot(`plugin-guide-${appearance}-desktop`, false, first);
  }
  await first.evaluate(() => {
    const { sources } = (globalThis as any).jellyfesh;
    for (const plugin of sources.host.plugins) {
      if (!plugin.id.startsWith('org.jellyfesh.')) continue;
      Object.defineProperty(plugin, 'official', { get: () => true });
      plugin.state.enabled = true;
    }
    sources.refresh();
  });
  await guide.getByRole('button', { name: 'Continue' }).click();
  await expect(guide.getByRole('button', { name: /^Navidrome/ })).toBeVisible();
  for (const appearance of APPEARANCES) {
    await setLook(appearance, 'artwork', null, first);
    await shot(`plugin-guide-source-${appearance}-desktop`, false, first);
  }
  await own.close();
}

/**
 * Allow Unofficial Plugins and its one warning (ADR-0033), before anything has turned the switch
 * on: the end of Settings › Sources, where the unofficial NetEase Cloud Music and QQ Music plugins
 * the app comes with are listed, turned off, above the switch. The warning is accepted, as the first
 * sign-in would ask anyway (this build's plugins are all unofficial).
 */
async function shootUnofficialWarning() {
  await openSourcesSettings(page);
  // The unofficial plugins' cards at the top, the official ones (unsigned here) scrolled above.
  await sourceCard(page, 'NetEase Cloud Music (Unofficial)').evaluate((element) => {
    element.scrollIntoView({ block: 'start' });
    document.getElementById('main')?.scrollBy(0, -24);
  });
  const section = page.getByRole('region', { name: 'Unofficial Plugins' });
  const allow = section.getByRole('switch', { name: 'Allow Unofficial Plugins' });
  await expect(allow).not.toBeChecked();
  await allow.click();
  const warning = page.getByRole('dialog', { name: 'Allow Unofficial Plugins?' });
  await expect(warning.getByText('Plugins you install from files are not made or checked by Jellyfesh.')).toBeVisible();
  for (const appearance of APPEARANCES) {
    await setLook(appearance);
    await shot(`unofficial-plugins-${appearance}-desktop`);
  }
  await setLook('light');
  await warning.getByRole('button', { name: 'I Understand, Allow' }).click();
  await expect(allow).toBeChecked();
}

/** A page in both appearances on both forms: `<stem>-<light|dark>-<desktop|phone>`. */
async function everyLook(stem: string, open: (form: Form) => Promise<void>, forms: Form[] = ['desktop', 'phone']) {
  for (const form of forms) {
    await page.setViewportSize(FORMS[form]);
    await open(form);
    for (const appearance of APPEARANCES) {
      await setLook(appearance);
      await shot(`${stem}-${appearance}-${form}`);
    }
  }
  await page.setViewportSize(DESKTOP);
  await setLook('light');
}

test.beforeAll(async ({ browser }: { browser: Browser }) => {
  root = mkdtempSync(join(tmpdir(), 'jf-shots-'));
  for (const song of FOLDER_SONGS) {
    const file = join(root, 'Music', song.path);
    mkdirSync(join(file, '..'), { recursive: true });
    const cover = png(600, song.cover[0], song.cover[1]);
    writeFileSync(
      file,
      taggedWav(4, song.hz, { title: song.title, artist: song.artist, album: song.album ?? undefined, track: song.track ?? undefined, year: 2026, cover }),
    );
    if (song.lyrics) writeFileSync(file.replace(/\.wav$/, '.lrc'), `${song.lyrics}\n`);
  }
  // A context of its own, so that Settings › Downloads can open a second page in it.
  context = await browser.newContext({ viewport: DESKTOP, deviceScaleFactor: 1 });
  page = await context.newPage();
  // The folder picker of browsers that keep no folders (Playwright cannot drive the native one).
  await page.addInitScript(() => {
    delete (window as unknown as { showDirectoryPicker?: unknown }).showDirectoryPicker;
  });
  await shootOpening();
  await shootWelcome();
  await shootPluginGuide(browser);
  await openApp(page);
  await shootUnofficialWarning();
  await signInSubsonic(page);
  await signInJellyfinByName();
  await nav(page, 'Settings').click();
  await page.getByRole('tab', { name: 'Library' }).click();
  const chooser = page.waitForEvent('filechooser');
  await page.getByRole('button', { name: 'Add Folder…' }).click();
  await (await chooser).setFiles(join(root, 'Music'));
  await expect.poll(() => page.evaluate(() => (globalThis as any).jellyfesh.library.stats.tracks), { timeout: 30_000 }).toBe(FOLDER_SONGS.length);

  // Hearts, a Jellyfesh playlist and plays, as someone who has used Jellyfesh a while has them.
  await page.evaluate(async (subsonic) => {
    const app = (globalThis as any).jellyfesh;
    const library = app.library.songs('title', false).map((item: any) => ({ plugin: 'library', item }));
    const byTitle = (title: string) => library.find((s: any) => s.item.title === title);
    const server = new Map<string, any>();
    for (const title of ['Night Ferry', 'Lanterns', 'Rope and Mast', 'Still Water', 'Morning Harbour']) {
      const item = (await app.sources.get(subsonic).search(title, 5, 8000, ['Track'])).items.find((i: any) => i.title === title);
      if (item) server.set(title, { plugin: subsonic, item });
    }
    const fromServer = (title: string) => server.get(title);
    const hearted = [byTitle('Salt Lamp'), fromServer('Night Ferry'), byTitle('Glass Orchard'), fromServer('Lanterns')];
    for (const song of hearted) if (song) app.collections.setFavorite(song, true);
    const id = app.collections.createPlaylist('Evening Drive');
    app.collections.addToPlaylist(
      id,
      [byTitle('Driftwood Radio'), fromServer('Rope and Mast'), byTitle('Night Kiosk'), fromServer('Still Water'), byTitle('Morning Static')].filter(Boolean),
    );
    app.collections.createPlaylist('Rainy Mornings');
    let at = Date.now() - 3 * 86_400_000;
    const plays: [any, number][] = [
      [byTitle('Low Clouds'), 3],
      [fromServer('Morning Harbour'), 5],
      [byTitle('Night Kiosk'), 2],
      [fromServer('Night Ferry'), 1],
      [byTitle('Salt Lamp'), 4],
    ];
    for (const [song, times] of plays) {
      for (let n = 0; n < times && song; n++) {
        at += 3_600_000;
        app.collections.recordPlay(song, at, true);
      }
    }
  }, SUBSONIC_ID);
});

test.afterAll(async () => {
  await context.close();
  rmSync(root, { recursive: true, force: true });
});

test('the page layouts', async () => {
  // v0.1.2 (ADR-0050): the places in a bar at the top, over a Compact Home, and as an icon rail. Before
  // anything is searched for, so that the bar's field is empty.
  const layout = (navigation: string, home_layout: string) =>
    page.evaluate((part) => (globalThis as any).jellyfesh.settings.update((d: any) => Object.assign(d, part)), { navigation, home_layout });
  const recent = page.getByRole('region', { name: 'Recently Played' });
  await layout('top_bar', 'compact');
  await everyLook(
    'home-top-bar-compact',
    async () => {
      await go('home');
      await expect(recent.getByRole('button', { name: 'Play Salt Lamp' }).first()).toBeVisible();
    },
    ['desktop'],
  );
  await layout('rail', 'shelves');
  await everyLook(
    'home-icon-rail',
    async () => {
      await go('home');
      await expect(recent).toBeVisible();
    },
    ['desktop'],
  );
  await layout('sidebar', 'shelves');
});

test('the library places', async () => {
  await everyLook('home', async (form) => {
    await go('home');
    for (const source of ['Subsonic', 'Jellyfin']) {
      await expect(page.getByRole('region', { name: source }).getByRole('button', { name: 'Open Albums' })).toBeVisible();
    }
    await expect(page.getByRole('region', { name: 'Recently Played' })).toBeVisible();
    // On a phone, For You is a section of Home, after the library's size, with Radio's card first.
    if (form === 'phone') {
      const forYou = page.getByRole('region', { name: 'For You' });
      await expect(forYou.getByRole('region', { name: 'Radio' }).getByRole('button', { name: 'Start Radio' })).toBeVisible();
      await expect(forYou.getByRole('heading', { name: 'Because You Played Paper Moth', level: 3 })).toBeVisible({ timeout: 30_000 });
      await expect(forYou.getByRole('heading', { name: 'Because You Played Lumen Drift', level: 3 })).toBeVisible();
    }
    await expect(page.getByRole('status')).toHaveCount(0);
  });
  await everyLook(
    'for-you',
    async () => {
      await go('foryou');
      await expect(page.getByRole('heading', { name: 'For You', level: 1 })).toBeVisible();
      // Radio's card first (ADR-0035), with Start Radio: there are liked songs to start from.
      await expect(page.getByRole('region', { name: 'Radio' }).getByRole('button', { name: 'Start Radio' })).toBeVisible();
      await expect(page.getByRole('heading', { name: 'Because You Played Paper Moth', level: 2 })).toBeVisible({ timeout: 30_000 });
      await expect(page.getByRole('heading', { name: 'Because You Played Lumen Drift', level: 2 })).toBeVisible();
    },
    ['desktop'],
  );
  await everyLook('albums', async () => {
    await go('albums');
    await expect(page.getByRole('button', { name: 'Open Quiet Reef' })).toBeVisible();
  });
  await everyLook('artists', async () => {
    await go('artists');
    await expect(page.getByRole('button', { name: 'Open Paper Moth' })).toBeVisible();
  });
  await everyLook('songs', async () => {
    await go('songs');
    await expect(page.getByRole('button', { name: 'Play Driftwood Radio' })).toBeVisible();
  });
  await everyLook('playlists', async () => {
    await go('playlists');
    await expect(page.getByRole('button', { name: 'Open Evening Drive' })).toBeVisible();
    await expect(page.getByRole('region', { name: 'Subsonic' }).getByRole('button', { name: 'Open Evening Walk' })).toBeVisible();
    await expect(page.getByRole('region', { name: 'Jellyfin' }).getByRole('button', { name: 'Open Evening Walk' })).toBeVisible();
  });
  await everyLook('playlist', async () => {
    await go('playlists');
    await page.getByRole('button', { name: 'Open Evening Drive' }).click();
    await expect(page.getByRole('list', { name: 'Evening Drive' }).getByRole('listitem')).toHaveCount(5);
  });
  await everyLook('favourites', async () => {
    await go('favourites');
    await expect(page.getByRole('list', { name: 'Favourites' }).getByRole('listitem')).toHaveCount(4);
    await expect(page.getByRole('region', { name: 'Subsonic' }).getByRole('group', { name: 'Songs' })).toBeVisible();
  });
  await everyLook('search', async () => {
    await go('search');
    await page.getByRole('searchbox', { name: 'Search' }).fill('lantern');
    // The same song on both servers shows once, where it answered first, "also in" the other.
    await expect(page.getByText(/Also in (Subsonic|Jellyfin)/).first()).toBeVisible();
    await expect(page.getByRole('tab', { name: 'Jellyfin' })).toBeVisible();
    await page.getByRole('searchbox', { name: 'Search' }).blur();
  });
  await everyLook('search-source', async () => {
    await go('search');
    await page.getByRole('tab', { name: 'Subsonic' }).click();
    await expect(page.getByRole('tabpanel').getByRole('region', { name: 'Songs' })).toBeVisible();
  });
  await everyLook('sources', async () => {
    await go('sources');
    await expect(page.getByRole('heading', { name: 'Sources', level: 1 })).toBeVisible();
  });
  // A source's own page: its Discover shelves, with Accounts and Browse.
  await everyLook('discover', openSubsonicPage, ['desktop']);
});

test('an album', async () => {
  await everyLook('album', async (form) => {
    await openAlbum(page, 'Jellyfin', 'Slow Tide');
    if (form === 'desktop') await page.getByRole('button', { name: 'Play Rope and Mast' }).hover();
  });
  // A track number turns into a play glyph under the pointer.
  await openAlbum(page, 'Jellyfin', 'Slow Tide');
  await page.getByRole('button', { name: 'Play Rope and Mast' }).hover();
  await shot('album-light-desktop', true);
});

test('Settings', async () => {
  // Show the swatches: a fixed accent, the default hue's swatch.
  await page.evaluate(() => (globalThis as any).jellyfesh.settings.update((d: any) => (d.hue_source = { kind: 'fixed', hue: 250 })));
  for (const form of ['desktop', 'phone'] as const) {
    await page.setViewportSize(form === 'desktop' ? DESKTOP_TALL : PHONE);
    await go('settings');
    await page.getByRole('tab', { name: 'Appearance' }).click();
    await expect(page.getByRole('heading', { name: 'Theme' })).toBeVisible();
    for (const appearance of APPEARANCES) {
      await setLook(appearance);
      await shot(`preferences-appearance-${appearance}-${form}`);
    }
    await page.getByRole('tab', { name: 'Playback' }).click();
    await expect(page.getByRole('heading', { name: 'Streaming' })).toBeVisible();
    for (const appearance of APPEARANCES) {
      await setLook(appearance);
      await shot(`preferences-playback-${appearance}-${form}`);
    }
  }
  await page.setViewportSize(DESKTOP);
  await page.evaluate(() => (globalThis as any).jellyfesh.settings.update((d: any) => (d.hue_source = { kind: 'artwork' })));
  await setLook('light');
});

test('the player bar and its quality menu', async () => {
  await holdOnLyrics();
  await expect(page.getByRole('region', { name: 'Now Playing' })).toBeVisible();
  for (const appearance of APPEARANCES) {
    await setLook(appearance);
    await shot(`player-bar-${appearance}-desktop`);
  }
  for (const appearance of APPEARANCES) {
    await setLook(appearance);
    await page.getByRole('button', { name: /^Quality: / }).first().click();
    await expect(page.getByRole('menu', { name: 'Streaming Quality' })).toBeVisible();
    await shot(`quality-menu-${appearance}-desktop`, true);
    await closeMenu();
  }
  await setLook('light');
});

test('Now Playing on a desktop', async () => {
  await holdOnLyrics();
  await page.getByRole('button', { name: 'Open Now Playing' }).click();
  await expect(page.locator('.line.active')).toBeVisible();
  // The three backdrops: Artwork, Blurred Cover (v0.0.10) and Misty.
  for (const style of ['artwork', 'blurred_cover', 'misty'] as const) {
    for (const appearance of APPEARANCES) {
      await setLook(appearance, style);
      await shot(`now-playing-${style.replace('_', '-')}-${appearance}-desktop`);
    }
  }
  // The Info pane: About This Song, then Audio.
  const views = page.getByRole('toolbar', { name: 'Now Playing views' });
  await views.getByRole('button', { name: 'Info' }).click();
  await expect(page.getByRole('heading', { name: 'About This Song' })).toBeVisible();
  for (const appearance of APPEARANCES) {
    await setLook(appearance);
    await shot(`now-playing-info-${appearance}-desktop`);
  }
  await views.getByRole('button', { name: 'Lyrics' }).click();
  await setLook('dark', 'artwork', 'zh-Hans');
  await page.getByRole('button', { name: '播放队列' }).click();
  await shot('now-playing-queue-zh-hans-dark-desktop');
  await setLook('light', 'artwork', null);
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog', { name: 'Now Playing' })).toBeHidden();
});

test('the lyrics’ menu beside the lyrics', async () => {
  // v0.2.0 (ADR-0059): Lyrics Look, open over Now Playing while a line is sung.
  const menu = page.getByRole('dialog', { name: 'Lyrics Look' });
  for (const form of Object.keys(FORMS) as Form[]) {
    await page.setViewportSize(DESKTOP);
    await holdOnLyrics();
    await page.setViewportSize(FORMS[form]);
    await page.getByRole('button', { name: 'Open Now Playing' }).click();
    // It opens on the pane it showed last.
    if (!(await page.locator('.line.active').isVisible())) await page.getByRole('button', { name: 'Lyrics', exact: true }).click();
    await expect(page.locator('.line.active')).toBeVisible();
    await page.getByRole('button', { name: 'Lyrics Look' }).click();
    await expect(menu).toBeVisible();
    for (const appearance of APPEARANCES) {
      await setLook(appearance);
      await shot(`lyrics-look-${appearance}-${form}`);
    }
    await setLook('light');
    await page.keyboard.press('Escape');
    await expect(menu).toBeHidden();
    await page.keyboard.press('Escape');
    await expect(page.getByRole('dialog', { name: 'Now Playing' })).toBeHidden();
  }
  await page.setViewportSize(DESKTOP);
});

test('Now Playing on a phone', async () => {
  await page.setViewportSize(PHONE);
  await page.getByRole('button', { name: 'Open Now Playing' }).click();
  for (const [style, appearance] of [
    ['artwork', 'light'],
    ['artwork', 'dark'],
    ['blurred_cover', 'light'],
    ['blurred_cover', 'dark'],
    ['misty', 'light'],
    ['misty', 'dark'],
  ] as const) {
    await setLook(appearance, style);
    await shot(`now-playing-${style.replace('_', '-')}-${appearance}-phone`);
  }
  await setLook('dark', 'artwork');
  await page.getByRole('button', { name: 'Lyrics' }).click();
  await shot('now-playing-lyrics-artwork-dark-phone');
  // The quality menu, from Now Playing (the capsule has no badge).
  for (const appearance of APPEARANCES) {
    await setLook(appearance);
    await page.getByRole('button', { name: /^Quality: / }).first().click();
    await expect(page.getByRole('menu', { name: 'Streaming Quality' })).toBeVisible();
    await shot(`quality-menu-${appearance}-phone`, true);
    await closeMenu();
  }
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog', { name: 'Now Playing' })).toBeHidden();
  await page.setViewportSize(DESKTOP);
  await setLook('light');
});

test('the mini player', async ({ browser }) => {
  // v0.1.2 (ADR-0049): the three layouts, each window alone and as large as the page asks for, at twice
  // the pixels: the website shows them at their own size.
  const sharp = await browser.newContext({ viewport: DESKTOP, deviceScaleFactor: 2 });
  await sharp.addInitScript(() => {
    // The size the window is asked for: this browser gives it another.
    const pip = (window as any).documentPictureInPicture;
    const request = pip?.requestWindow.bind(pip);
    if (!pip) return;
    pip.requestWindow = async (options: { width: number; height: number }) => {
      (window as any).askedFor = options;
      const win = await request(options);
      win.resizeBy = (x: number, y: number) => ((window as any).askedFor = { width: win.innerWidth + x, height: win.innerHeight + y });
      return win;
    };
  });
  const other = await sharp.newPage();
  try {
    await openApp(other);
    await signInSubsonic(other);
    await holdOnLyrics(other);
    const opened = sharp.waitForEvent('page');
    await other.getByRole('region', { name: 'Now Playing' }).getByRole('button', { name: 'Open Mini Player' }).click();
    const mini = await opened;
    await expect(mini.locator('.title')).toHaveText('Morning Harbour');
    for (const layout of ['card', 'cover', 'bar']) {
      await other.evaluate((layout) => (globalThis as any).jellyfesh.settings.update((d: any) => (d.mini_player.layout = layout)), layout);
      await mini.waitForTimeout(200);
      const { width, height } = await other.evaluate(() => (window as any).askedFor as { width: number; height: number });
      await mini.setViewportSize({ width, height });
      for (const appearance of APPEARANCES) {
        await setLook(appearance, 'artwork', null, other);
        // The cover's title and buttons show while the pointer is there.
        if (layout === 'cover') await mini.mouse.move(width / 2, height / 3);
        await shot(`mini-player-${layout}-${appearance}-desktop`, layout === 'cover', mini);
      }
    }
  } finally {
    await sharp.close();
  }
});

test('Radio, started from Favourites', async () => {
  // Radio (ADR-0035) from the liked songs (two of the folder's, two of the server's): it plays one
  // of them and queues songs like them. Its picks are random, so the queue differs from run to run.
  await go('favourites');
  await page.getByRole('button', { name: 'Radio', exact: true }).click();
  await expect.poll(() => page.evaluate(() => (globalThis as any).jellyfesh.player.queue.length), { timeout: 30_000 }).toBeGreaterThan(3);
  await page.evaluate(() => (globalThis as any).jellyfesh.player.pause());
  // The player bar's Radio glyph opens Now Playing's queue, which says it plays from Radio.
  await page.getByRole('region', { name: 'Now Playing' }).getByRole('button', { name: 'Playing from Radio' }).click();
  const status = page.getByRole('status').filter({ hasText: 'Playing from Radio' });
  await expect(status.getByRole('button', { name: 'Stop Radio' })).toBeVisible();
  // The rows' covers load as they come into view.
  await page.waitForTimeout(1500);
  for (const appearance of APPEARANCES) {
    await setLook(appearance);
    await shot(`radio-queue-${appearance}-desktop`);
  }
  await setLook('light');
  await status.getByRole('button', { name: 'Stop Radio' }).click();
  await expect(status).toBeHidden();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog', { name: 'Now Playing' })).toBeHidden();
  // The later pictures' player bar holds Morning Harbour, as before Radio.
  await holdOnLyrics();
});

test('Settings › Downloads', async () => {
  // File Names as name parts (ADR-0034), with the Folder row as Chrome and Edge show it: in a
  // second page of the same browser profile, which keeps Chromium's folder picker (the first page's
  // is taken away so that Add Folder… takes files).
  const second = await context.newPage();
  try {
    await openApp(second);
    await nav(second, 'Settings').click();
    await second.getByRole('tab', { name: 'Downloads' }).click();
    await expect(second.getByRole('list', { name: 'Name Parts' }).getByRole('button')).toHaveText(['Album Artist', '/', 'Album', '/', 'Track Number', '␣', 'Title']);
    await expect(second.getByText('Preview: Album Artist/Album/01 Title.flac')).toBeVisible();
    await expect(second.getByRole('button', { name: 'Choose Folder…' })).toBeVisible();
    for (const appearance of APPEARANCES) {
      await setLook(appearance, 'artwork', null, second);
      await shot(`downloads-names-${appearance}-desktop`, false, second);
    }
    await setLook('light', 'artwork', null, second);
  } finally {
    await second.close();
  }
  await setLook('light');
});

test('a CSV playlist imported', async () => {
  // Columns as Exportify names them (invented rows): songs in the folder, on the server, and two
  // that are nowhere, which the sheet lists.
  const csv = [
    'Track URI,Track Name,Artist Name(s),Album Name,Track Duration (ms),ISRC',
    ',Driftwood Radio,Paper Moth,Quiet Reef,4000,',
    ',Night Ferry,Tidal Choir,Paper Lanterns,8000,',
    ',夜の観覧車,Lumen Drift,,4000,',
    ',Rope and Mast,Glass Harbour,Slow Tide,8000,',
    ',Lantern Bus 29,Moss Telegraph,Night Routes,201000,',
    ',Window Rain,Paper Moth,Kite Weather,4000,',
    ',Still Water,Glass Harbour,Slow Tide,8000,',
    ',Silver Kettle Waltz,Blue Thimble,Kitchen Songs,187000,',
  ].join('\r\n');
  await go('playlists');
  await page.locator('input[type=file][accept*=".csv"]').setInputFiles({ name: 'Long Weekend.csv', mimeType: 'text/csv', buffer: Buffer.from(csv) });
  const sheet = page.getByRole('dialog', { name: 'Import “Long Weekend”' });
  await expect(sheet.getByText('6 of 8 songs found')).toBeVisible({ timeout: 30_000 });
  await expect(sheet.getByText('Silver Kettle Waltz')).toBeVisible();
  // The file was chosen by the test, not with the pointer, so the sheet's first button shows the
  // keyboard's focus ring; a person picking the file sees none.
  await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
  for (const appearance of APPEARANCES) {
    await setLook(appearance);
    await shot(`csv-import-${appearance}-desktop`);
  }
  await sheet.getByRole('button', { name: 'Done' }).click();
  await expect(page.getByRole('heading', { name: 'Long Weekend', level: 1 })).toBeVisible();
  await setLook('light');
});

test('a source’s accounts', async () => {
  await openSubsonicPage();
  // A second account (the mock server's "newcomer"), then the first one again.
  await page.getByRole('button', { name: 'Accounts' }).click();
  await page.getByRole('menu').getByRole('menuitem', { name: 'Add Account…' }).click();
  const sheet = page.getByRole('dialog', { name: 'Sign In to Subsonic' });
  await sheet.getByRole('button', { name: 'Sign In', exact: true }).click();
  await sheet.getByLabel('User Name').fill(NEWCOMER);
  await sheet.getByLabel('Password').fill(PASSWORD);
  await sheet.getByRole('button', { name: 'Sign In', exact: true }).click();
  await expect(sheet.getByText(`Signed in as ${NEWCOMER}.`)).toBeVisible();
  await sheet.getByRole('button', { name: 'Done' }).click();
  await expect(page.getByText(`Signed in as ${NEWCOMER}`, { exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Accounts' }).click();
  await page.getByRole('menu').getByRole('menuitemcheckbox', { name: USER }).click();
  await expect(page.getByText(`Signed in as ${USER}`, { exact: true })).toBeVisible();
  await expect(page.getByRole('region', { name: 'Recently Added' })).toBeVisible();
  for (const appearance of APPEARANCES) {
    await setLook(appearance);
    await toTop();
    await page.getByRole('button', { name: 'Accounts' }).click();
    await expect(page.getByRole('menu').getByRole('menuitemcheckbox', { name: USER })).toHaveAttribute('aria-checked', 'true');
    await shot(`source-accounts-${appearance}-desktop`, true);
    await closeMenu();
  }
  // Settings › Sources lists the same accounts.
  await go('settings');
  await page.getByRole('tab', { name: 'Sources' }).click();
  await expect(sourceCard(page, 'Subsonic').getByRole('list', { name: 'Accounts' }).getByRole('button')).toHaveText([USER, NEWCOMER]);
  await setLook('light');
});

test('Download in a song’s menu', async () => {
  // Jellyfesh Web downloads one song at a time, through the browser, without asking first (ADR-0033
  // §2). Only the menu is shown.
  await openAlbum(page, 'Subsonic', 'Slow Tide');
  for (const appearance of APPEARANCES) {
    await setLook(appearance);
    await page.getByRole('button', { name: 'More for Rope and Mast' }).click();
    await expect(page.getByRole('menuitem', { name: 'Download' })).toBeVisible();
    await shot(`download-menu-${appearance}-desktop`, true);
    await closeMenu();
  }
  await setLook('light');
});

test('the Download sheet', async () => {
  // v0.1.1 (ADR-0041): Download opens its sheet first, filled in from Settings › Downloads. In a
  // second page of the same profile, which keeps Chromium's folder picker, so that the Folder row is
  // as Chrome and Edge show it. Cancel closes it without downloading.
  const second = await context.newPage();
  try {
    await second.setViewportSize(DESKTOP_SHEET);
    await openApp(second);
    await openAlbum(second, 'Subsonic', 'Slow Tide');
    await second.getByRole('button', { name: 'More for Rope and Mast' }).click();
    await second.getByRole('menuitem', { name: 'Download' }).click();
    const sheet = second.getByRole('dialog', { name: 'Download “Rope and Mast”' });
    await expect(sheet.getByRole('button', { name: 'Choose Folder…' })).toBeVisible();
    await expect(sheet.getByText('Preview: Album Artist/Album/01 Title.flac')).toBeVisible();
    await expect(sheet.getByRole('button', { name: 'Download', exact: true })).toBeInViewport({ ratio: 1 });
    for (const appearance of APPEARANCES) {
      await setLook(appearance, 'artwork', null, second);
      await shot(`download-sheet-${appearance}-desktop`, false, second);
    }
    await setLook('light', 'artwork', null, second);
    await sheet.getByRole('button', { name: 'Cancel' }).click();
    await expect(sheet).toBeHidden();
  } finally {
    await second.close();
  }
  await setLook('light');
});

test('Sign In with QR Code', async () => {
  // Add Account… on the Jellyfin server's page (ADR-0036): the sheet starts at the server's name,
  // where Sign In with QR Code shows the Quick Connect code with a QR code of the server's Quick
  // Connect page under it. The sheet is closed before anything is approved, so no account is added.
  await go('sources');
  await page.getByRole('region', { name: 'Your Sources' }).getByRole('button', { name: /^Jellyfin/ }).click();
  await expect(page.getByRole('heading', { name: 'Jellyfin', level: 1 })).toBeVisible();
  await expect(page.getByRole('region', { name: 'Favourites' })).toBeVisible();
  await toTop();
  await page.getByRole('button', { name: 'Accounts' }).click();
  await page.getByRole('menu').getByRole('menuitem', { name: 'Add Account…' }).click();
  const sheet = page.getByRole('dialog', { name: 'Sign In to Jellyfin' });
  await sheet.getByRole('button', { name: 'Sign In with QR Code' }).click();
  await expect(sheet.getByRole('img', { name: 'Sign-in QR code' })).toHaveAttribute('data-page', new RegExp(`^${NAMED_JELLYFIN}/web/#/quickconnect\\?code=\\d{6}$`));
  await expect(sheet.getByText('Waiting for approval…')).toBeVisible();
  await toTop();
  for (const appearance of APPEARANCES) {
    await setLook(appearance);
    await shot(`sign-in-qr-${appearance}-desktop`);
  }
  await setLook('light');
  await page.keyboard.press('Escape');
  await expect(sheet).toBeHidden();
});

// Last: Pro and the playlist it sorts show in no other screenshot.
test('AI Sorting groups a playlist by language', async () => {
  await go('settings');
  await page.getByRole('tab', { name: 'Extensions' }).click();
  const card = sourceCard(page, 'AI Sorting');
  // The build's packages are unsigned here, so AI Sorting is unofficial: on since signing in turned
  // on Allow Unofficial Plugins, and every unofficial plugin with it.
  const enabled = card.getByRole('switch', { name: 'Enabled' });
  await expect(enabled).toBeChecked();
  await expect(page.getByText('AI Lyrics, AI Sorting and Customize are part of Jellyfesh Pro.')).toBeVisible();

  // A playlist of songs in several languages, from the folder and the server.
  const name = 'Window Seat';
  await page.evaluate(
    async ({ subsonic, name }) => {
      const app = (globalThis as any).jellyfesh;
      const library = app.library.songs('title', false);
      const own = (title: string) => ({ plugin: 'library', item: library.find((s: any) => s.title === title) });
      const server = async (title: string) => ({
        plugin: subsonic,
        item: (await app.sources.get(subsonic).search(title, 5, 8000, ['Track'])).items.find((i: any) => i.title === title),
      });
      const songs = [
        await server('Morning Harbour'),
        own('夜の観覧車'),
        own('Salt Lamp'),
        own('새벽 정류장'),
        await server('海の灯'),
        own('雨后的车站'),
        await server('Night Ferry'),
      ];
      if (songs.some((song) => !song.item)) throw new Error('a song of the playlist is missing');
      app.collections.addToPlaylist(app.collections.createPlaylist(name), songs);
    },
    { subsonic: SUBSONIC_ID, name },
  );
  await go('playlists');
  await page.getByRole('button', { name: `Open ${name}`, exact: true }).click();
  await expect(page.getByRole('list', { name }).getByRole('listitem')).toHaveCount(7);

  // Without Pro, Sort… opens the Pro sheet (ADR-0032): what Pro adds, and Enter Code…, for the
  // website.
  await page.getByRole('button', { name: `More for ${name}` }).click();
  await page.getByRole('menuitem', { name: 'Sort…' }).click();
  const offer = page.getByRole('dialog', { name: 'Jellyfesh Pro' });
  await expect(offer.getByText(/^AI Lyrics makes synced lyrics for any song\./)).toBeVisible();
  await toTop();
  for (const appearance of APPEARANCES) {
    await setLook(appearance);
    await shot(`pro-sheet-${appearance}-desktop`);
  }
  await setLook('light');
  // The test code, which the mock list lists (tests/mock/procodes.mjs).
  await offer.getByRole('button', { name: 'Enter Code…' }).click();
  const entry = page.getByRole('dialog', { name: 'Enter Code' });
  await entry.getByLabel('Code').fill(TEST_CODE);
  await entry.getByRole('button', { name: 'Activate' }).click();
  await expect(entry).toBeHidden();
  await expect.poll(() => page.evaluate(() => (globalThis as any).jellyfesh.pro.snapshot.active)).toBe(true);
  await expect(page.getByText('Jellyfesh Pro is on.')).toBeHidden({ timeout: 10_000 });

  await page.getByRole('button', { name: `More for ${name}` }).click();
  await page.getByRole('menuitem', { name: 'Sort…' }).click();
  const sheet = page.getByRole('dialog', { name: `Sort “${name}”` });
  await sheet.getByRole('radiogroup', { name: 'Group By' }).getByRole('radio', { name: 'Language' }).check();
  const groups = sheet.getByRole('list', { name: 'Groups' }).getByRole('listitem');
  await expect(groups).toHaveText([/^\s*English\s*2 songs\s*$/, /^\s*Japanese\s*2 songs\s*$/, /^\s*Korean\s*1 song\s*$/, /^\s*Chinese\s*1 song\s*$/, /^\s*Unknown Language\s*1 song\s*$/], {
    timeout: 30_000,
  });
  await toTop();
  for (const appearance of APPEARANCES) {
    await setLook(appearance);
    await shot(`ai-sorting-${appearance}-desktop`);
  }
  await sheet.getByRole('button', { name: 'Done' }).click();
  await expect(sheet).toBeHidden();
  await setLook('light');
});

// After AI Sorting, which turned Pro on: Vinyl is part of Customize.
test('Now Playing with Vinyl', async () => {
  // v0.1.1 (ADR-0038 §4): the artwork as a record with the cover as its label, beside the lyrics and
  // Show Translations. Paused, as in the other pictures, the record rests where it stopped.
  await holdOnLyrics();
  await page.getByRole('button', { name: 'Open Now Playing' }).click();
  // Now Playing opens on the pane it showed last (Radio's queue).
  await page.getByRole('toolbar', { name: 'Now Playing views' }).getByRole('button', { name: 'Lyrics' }).click();
  await expect(page.locator('.line.active')).toBeVisible();
  const vinyl = page.getByRole('button', { name: 'Vinyl' });
  await vinyl.click();
  await expect(vinyl).toHaveAttribute('aria-pressed', 'true');
  await expect(page.locator('.hero .vinyl')).toBeVisible();
  for (const appearance of APPEARANCES) {
    await setLook(appearance);
    await shot(`now-playing-vinyl-${appearance}-desktop`);
  }
  await vinyl.click();
  await expect(vinyl).toHaveAttribute('aria-pressed', 'false');
  await setLook('light');
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog', { name: 'Now Playing' })).toBeHidden();
});

test('the shortcut keys in Customize', async () => {
  // v0.1.2 (ADR-0052): a row for each command, with its key.
  await go('settings');
  await page.getByRole('tab', { name: 'Extensions' }).click();
  await sourceCard(page, 'Customize').getByRole('button', { name: 'Settings', exact: true }).click();
  const sheet = page.getByRole('dialog', { name: 'Customize' });
  const heading = sheet.getByRole('heading', { name: 'Shortcut Keys' });
  await heading.evaluate((element) => element.scrollIntoView({ block: 'start' }));
  for (const appearance of APPEARANCES) {
    await setLook(appearance);
    await shot(`shortcut-keys-${appearance}-desktop`);
  }
  await setLook('light');
  await page.keyboard.press('Escape');
  await expect(sheet).toBeHidden();
});

test('Sign In This Device', async () => {
  // v0.1.2 (ADR-0054): the owner's list of codes names a server now, and the next visit offers to sign
  // in there, once. Nothing is sent before the person agrees.
  const list = async (server: unknown) => {
    const response = await fetch('http://127.0.0.1:4650/__mock/pro-codes', { method: 'POST', body: JSON.stringify({ server }) });
    expect(response.status).toBe(204);
  };
  await list(PRO_SERVER);
  try {
    await openApp(page);
    const offer = page.getByRole('dialog', { name: 'Sign In This Device' });
    await expect(offer).toBeVisible();
    for (const appearance of APPEARANCES) {
      await setLook(appearance);
      await shot(`sign-in-device-${appearance}-desktop`);
    }
    await setLook('light');
  } finally {
    await list(null);
  }
});

test('an account for Jellyfesh Pro', async ({ browser }) => {
  // v0.2.0 (ADR-0057): signing in with a name and a password, and the account's devices. The server is the
  // tests' own (tests/mock/proaccounts.mjs); the name, the password and the devices are invented.
  const list = async (server: unknown) => {
    const response = await fetch('http://127.0.0.1:4650/__mock/pro-codes', { method: 'POST', body: JSON.stringify({ server }) });
    expect(response.status).toBe(204);
  };
  const PASSWORD_HERE = 'correct horse battery staple';
  const server = new ProAccounts();
  const laptop = { device: 'cd'.repeat(16), platform: 'windows', model: 'Surface Laptop', os: 'Windows 11' };
  await server.make('Mira', PASSWORD_HERE, { pro: true, limit: 5, devices: [phone(), phone(laptop)] });
  await list(PRO_SERVER);
  const own = await browser.newContext({ viewport: DESKTOP });
  try {
    // The account lists this browser too: by the name of one that people have, not the tests'.
    await own.addInitScript(() => {
      const brands = [{ brand: 'Google Chrome', version: '144' }];
      const all = { platformVersion: '26.2.0', model: '', fullVersionList: brands };
      Object.defineProperty(navigator, 'userAgentData', { value: { brands, platform: 'macOS', getHighEntropyValues: async () => all } });
    });
    const first = await own.newPage();
    await first.route(`${PRO_SERVER.url}/**`, async (route) => {
      const request = route.request();
      const { status, body } = await server.answer(request.method(), new URL(request.url()).pathname, request.postData());
      await route.fulfill({ status, headers: { 'access-control-allow-origin': '*', 'content-type': 'application/json' }, body });
    });
    await openApp(first);
    await first.evaluate(() => (globalThis as any).jellyfesh.nav.switchTab('settings'));
    await first.getByRole('tab', { name: 'Extensions' }).click();
    const pro = first.getByRole('region', { name: 'Jellyfesh Pro' });
    // The cards below count as unofficial in this unsigned build: out of sight, as in the other pictures.
    await first.locator('section[aria-labelledby="installed-title"]').evaluate((element: HTMLElement) => (element.style.visibility = 'hidden'));
    await pro.getByRole('button', { name: 'Sign In…', exact: true }).click();
    const sheet = first.getByRole('dialog', { name: 'Sign In to Jellyfesh Pro' });
    await sheet.getByLabel('Account Name').fill('Mira');
    await sheet.getByLabel('Password', { exact: true }).fill(PASSWORD_HERE);
    for (const appearance of APPEARANCES) {
      await setLook(appearance, 'artwork', null, first);
      await shot(`account-sign-in-${appearance}-desktop`, false, first);
    }
    await setLook('light', 'artwork', null, first);
    await sheet.getByRole('button', { name: 'Sign In', exact: true }).click();
    await expect(sheet).toHaveCount(0);
    await expect(first.getByText('Jellyfesh Pro is on.')).toBeHidden({ timeout: 10_000 });
    await pro.getByRole('button', { name: 'Your Account…' }).click();
    const yours = first.getByRole('dialog', { name: 'Your Account' });
    await expect(yours.getByRole('list', { name: 'Devices' }).getByRole('listitem')).toHaveCount(3);
    for (const appearance of APPEARANCES) {
      await setLook(appearance, 'artwork', null, first);
      await shot(`your-account-${appearance}-desktop`, false, first);
    }
  } finally {
    await own.close();
    await list(null);
  }
});
