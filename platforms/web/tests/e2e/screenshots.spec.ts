// The reference screenshots in docs/screenshots/web/ (ADR-0023 §5: every reference page, light and
// dark, desktop and phone), and the v0.0.10 screens the website shows (For You, a CSV import, a
// source's accounts, Download in an album's menu, the Blurred Cover backdrop and AI Sorting), taken
// from the app running against the mock servers and a generated music folder (invented names,
// generated tones and gradient covers): every file name ends in -mock-server.png, and the website
// captions the ones it shows as sample music. Only with JF_SCREENSHOTS=1:
//
//   JF_SCREENSHOTS=1 npx playwright test screenshots --trace off
//
// then `python3 tools/release/build_site.py --page-shots` makes the home page's pictures from them.
//
// * The player is stopped at the same moment in every run (paused, then sought), so nothing that
//   moves while a song plays differs from one run to the next.
// * AI Sorting needs Jellyfesh Pro. Its case enters the test licence key that sorting.spec.ts uses,
//   which is valid only in a build whose WebAssembly was made with that key's public key, as
//   .github/workflows/web.yml builds it for the tests:
//
//     JF_LICENCE_PUBLIC_KEYS=3:ea4a6c63e29c520abef5507b132ec5f9954776aebebe7b92421eea691446d22c npm run build
//
//   It waits for the "Jellyfesh Pro is on." notice to go before it shoots, and it runs last, so Pro
//   and the playlist it sorts show in no other screenshot.

import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { type Browser, expect, type Page, test } from '@playwright/test';
import { png, taggedWav } from '../mock/media.mjs';
import {
  NEWCOMER,
  nav,
  openAlbum,
  openApp,
  PASSWORD,
  signInJellyfinQuickConnect,
  signInSubsonic,
  sourceCard,
  USER,
  waitPlaying,
} from './helpers';

test.skip(!process.env.JF_SCREENSHOTS, 'screenshots only with JF_SCREENSHOTS=1');
test.describe.configure({ mode: 'serial' });

const OUT = fileURLToPath(new URL('../../../../docs/screenshots/web/', import.meta.url));
const DESKTOP = { width: 1280, height: 800 };
/** Tall enough for the whole Appearance section of Settings. */
const DESKTOP_TALL = { width: 1280, height: 1380 };
const PHONE = { width: 390, height: 844 };
const FORMS = { desktop: DESKTOP, phone: PHONE } as const;
type Form = keyof typeof FORMS;
const APPEARANCES = ['light', 'dark'] as const;

const SUBSONIC_ID = 'org.jellyfesh.subsonic';
/** The licence key sorting.spec.ts enters (test key id 3; see the top of this file). */
const TEST_LICENCE =
  'JFP1-041G206H-K15G8DBZ-DZ551Q00-027GMPAK-R7TM0PRH-2GFH5QRA-K26A0QNG-G70MXPV0-X5AJ08P5-1YMJF4ND-X4W1E3G4-R8SQ37PN-KVCR8PMT-W25FVS80-WJF8PCD6-Z0D88P84';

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

let page: Page;
let root: string;

type Backdrop = 'artwork' | 'blurred_cover' | 'misty';

async function setLook(appearance: 'light' | 'dark', style: Backdrop = 'artwork', language: string | null = null) {
  await page.evaluate(
    ({ appearance, style, language }) =>
      (globalThis as any).jellyfesh.settings.update((d: any) => {
        d.appearance = appearance;
        d.style = style;
        d.language = language;
      }),
    { appearance, style, language },
  );
  await page.waitForTimeout(700);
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
async function holdOnLyrics() {
  await openAlbum(page, 'Subsonic', 'Slow Tide');
  await page.getByRole('button', { name: 'Play Morning Harbour' }).click();
  await waitPlaying(page, 'Morning Harbour');
  await page.evaluate(() => (globalThis as any).jellyfesh.player.pause());
  await page.evaluate(() => (globalThis as any).jellyfesh.player.seek(4500));
  await expect.poll(() => page.evaluate(() => Math.abs((globalThis as any).jellyfesh.player.positionMs - 4500) < 50)).toBe(true);
  await page.waitForTimeout(500);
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
async function shot(name: string, hovering = false) {
  if (!hovering) {
    const size = page.viewportSize()!;
    await page.mouse.move(size.width - 1, 1);
  }
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${OUT}${name}-mock-server.png` });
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
  page = await browser.newPage({ viewport: DESKTOP, deviceScaleFactor: 1 });
  // The folder picker of browsers that keep no folders (Playwright cannot drive the native one).
  await page.addInitScript(() => {
    delete (window as unknown as { showDirectoryPicker?: unknown }).showDirectoryPicker;
  });
  await openApp(page);
  await signInSubsonic(page);
  await signInJellyfinQuickConnect(page);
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
  await page.close();
  rmSync(root, { recursive: true, force: true });
});

test('the library places', async () => {
  await everyLook('home', async (form) => {
    await go('home');
    for (const source of ['Subsonic', 'Jellyfin']) {
      await expect(page.getByRole('region', { name: source }).getByRole('button', { name: 'Open Albums' })).toBeVisible();
    }
    await expect(page.getByRole('region', { name: 'Recently Played' })).toBeVisible();
    // On a phone, For You is a section of Home, after the library's size.
    if (form === 'phone') {
      const forYou = page.getByRole('region', { name: 'For You' });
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
  await expect(page.getByText(`Signed in as ${NEWCOMER}`)).toBeVisible();
  await page.getByRole('button', { name: 'Accounts' }).click();
  await page.getByRole('menu').getByRole('menuitemcheckbox', { name: USER }).click();
  await expect(page.getByText(`Signed in as ${USER}`)).toBeVisible();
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
  // Jellyfesh Web downloads one song at a time, through the browser. Only the menu is shown: the
  // first download from a build whose packages are unsigned asks first, as from a community plugin,
  // which this server's official plugin is not.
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

// Last: Pro and the playlist it sorts show in no other screenshot.
test('AI Sorting groups a playlist by language', async () => {
  await go('settings');
  await page.getByRole('tab', { name: 'Extensions' }).click();
  const card = sourceCard(page, 'AI Sorting');
  const enabled = card.getByRole('switch', { name: 'Enabled' });
  if (!(await enabled.isChecked())) {
    await enabled.click();
    // The build's packages are unsigned here: AI Sorting runs once the community disclosure is accepted.
    const allow = page.getByRole('button', { name: 'I Understand, Allow' });
    if (await allow.isVisible()) await allow.click();
  }
  await expect(enabled).toBeChecked();
  await page.getByRole('button', { name: 'Enter Licence Key…' }).click();
  const licence = page.getByRole('dialog', { name: 'Enter Licence Key' });
  await licence.getByLabel('Licence Key').fill(TEST_LICENCE);
  await licence.getByRole('button', { name: 'Activate' }).click();
  await expect(licence).toBeHidden();
  await expect(page.getByText('Jellyfesh Pro · Licence …YVYA')).toBeVisible();
  await expect(page.getByText('Jellyfesh Pro is on.')).toBeHidden({ timeout: 10_000 });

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
