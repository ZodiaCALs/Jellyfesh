// Rows, glass and Misty 1.2 (docs/ui.md, v0.0.10), against the mock Subsonic server: every song row
// shows the heart, which toggles the favourite; the artist and the album open their pages, the
// album has a column of its own on wide rows and is left out on its own page; phones keep the
// heart and More. The sidebar is Mist; menus open on solid Cloud, or on a 90 % frosted fill with
// Panel Material › Frosted, and stay solid under Reduce Motion and Transparency. Blurred Cover
// shows the cover itself behind Now Playing. Going back focuses the card that opened the page
// (PRI-06), and a resize keeps the page, the search text and playback (PRI-04).
//
// With JF_SHOTS=<folder>, it saves screenshots of each there.

import { expect, type Locator, type Page, test } from '@playwright/test';
import { keepLooks, nav, NEWCOMER, openAlbum, openApp, PASSWORD, settled, SHOWN, signInSubsonic, snapshot, sourceCard, USER, waitPlaying } from './helpers';

test.describe.configure({ mode: 'serial' });

const SHOTS = process.env.JF_SHOTS;
const DESKTOP = { width: 1280, height: 800 };

let page: Page;

test.beforeAll(async ({ browser }) => {
  page = await browser.newPage({ viewport: DESKTOP });
  await openApp(page);
  await signInSubsonic(page);
});

test.afterAll(async () => {
  await page.close();
});

async function shot(name: string) {
  if (!SHOTS) return;
  const size = page.viewportSize()!;
  await page.mouse.move(size.width - 2, size.height / 2);
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${SHOTS}/${name}.png`, animations: 'disabled' });
}

async function setAppearance(appearance: 'light' | 'dark') {
  await page.evaluate((appearance) => (globalThis as any).jellyfesh.settings.update((d: any) => (d.appearance = appearance)), appearance);
  await page.waitForTimeout(700);
}

/** The alpha of a computed colour: rgb() and rgba(), or color(srgb … / a) as color-mix() gives. */
function alphaOf(colour: string): number {
  const slash = colour.match(/\/\s*([\d.]+)\s*\)$/);
  if (slash) return Number(slash[1]);
  const rgba = colour.match(/^rgba\([^,]+,[^,]+,[^,]+,\s*([\d.]+)\)$/);
  return rgba ? Number(rgba[1]) : 1;
}

async function css(locator: Locator, property: string): Promise<string> {
  return locator.evaluate((element, property) => getComputedStyle(element).getPropertyValue(property), property);
}

/** A song row by its title, within `scope`. */
function rowOf(scope: Page | Locator, title: string): Locator {
  return scope.locator('.row', { has: page.getByRole('button', { name: `Play ${title}`, exact: true }) });
}

test('every song row shows the heart, the playing row too; it toggles the favourite', async () => {
  await openAlbum(page, 'Subsonic', 'Slow Tide');
  for (const title of ['Morning Harbour', 'Rope and Mast', 'Lanterns', 'Still Water']) {
    await expect(rowOf(page, title).getByRole('button', { name: `Add ${title} to Favourites` })).toBeVisible();
  }
  // On its own page an album is left out of its rows.
  await expect(page.locator('.row.song .album, .row.song .album-inline')).toHaveCount(0);

  await page.getByRole('button', { name: 'Play Lanterns' }).click();
  await waitPlaying(page, 'Lanterns');
  await page.evaluate(() => (globalThis as any).jellyfesh.player.pause());
  const lanterns = rowOf(page, 'Lanterns');
  await expect(lanterns).toHaveClass(/playing/);
  await expect(lanterns.getByRole('button', { name: 'Add Lanterns to Favourites' })).toBeVisible();
  await lanterns.getByRole('button', { name: 'Add Lanterns to Favourites' }).click();
  const liked = lanterns.getByRole('button', { name: 'Remove Lanterns from Favourites' });
  await expect(liked).toBeVisible();
  await expect(liked).toHaveClass(/on/);
  // The fixed columns line up: every heart and every length starts at the same x.
  const hearts = await page.locator('.row.song .heart').evaluateAll((all) => all.map((e) => Math.round(e.getBoundingClientRect().left)));
  expect(new Set(hearts).size).toBe(1);
  const lengths = await page.locator('.row.song .length').evaluateAll((all) => all.map((e) => Math.round(e.getBoundingClientRect().right)));
  expect(new Set(lengths).size).toBe(1);
  await shot('rows-album-light');
  await setAppearance('dark');
  await shot('rows-album-dark');
  await setAppearance('light');
  // The song menu agrees with the heart.
  await lanterns.getByRole('button', { name: 'More for Lanterns' }).click();
  await expect(page.getByRole('menu').getByRole('menuitem', { name: 'Remove from Favourites' })).toBeVisible();
  await page.keyboard.press('Escape');
});

test('the artist and the album open their pages; wide rows give the album its own column', async () => {
  await nav(page, 'Favourites').click();
  const songs = page.getByRole('region', { name: 'Subsonic' }).getByRole('group', { name: 'Songs' });
  const still = rowOf(songs, 'Still Water');
  await expect(still).toBeVisible();
  await expect(still.locator('.album')).toBeVisible();
  await expect(still.locator('.album-inline')).toBeHidden();
  await shot('rows-favourites-light');
  // The names take no Tab stop: the song menu has Go to Album and Go to Artist.
  await expect(still.locator('.album').getByRole('button', { name: 'Slow Tide' })).toHaveAttribute('tabindex', '-1');
  await still.locator('.album').getByRole('button', { name: 'Slow Tide' }).click();
  await expect(page.getByRole('heading', { name: 'Slow Tide', level: 1 })).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('heading', { name: 'Favourites', level: 1 })).toBeVisible();
  await rowOf(page.getByRole('region', { name: 'Subsonic' }), 'Still Water').locator('.names').getByRole('button', { name: 'Glass Harbour' }).click();
  await expect(page.getByRole('heading', { name: 'Glass Harbour', level: 1 })).toBeVisible();
  await page.keyboard.press('Escape');

  // Narrower rows: "Artist · Album" under the title.
  await page.setViewportSize({ width: 900, height: 800 });
  try {
    const narrow = rowOf(page.getByRole('region', { name: 'Subsonic' }).getByRole('group', { name: 'Songs' }), 'Still Water');
    await expect(narrow.locator('.album')).toBeHidden();
    await expect(narrow.locator('.album-inline')).toBeVisible();
    await expect(narrow.locator('.names')).toHaveText(/Glass Harbour · Slow Tide/);
    await shot('rows-narrow-light');
  } finally {
    await page.setViewportSize(DESKTOP);
  }
});

test('phones keep the artwork, the two lines, the heart and More; the names are text', async () => {
  await page.setViewportSize({ width: 390, height: 844 });
  try {
    await nav(page, 'Home').click();
    await page.evaluate(() => (globalThis as any).jellyfesh.nav.switchTab('favourites'));
    const still = rowOf(page.getByRole('region', { name: 'Subsonic' }).getByRole('group', { name: 'Songs' }), 'Still Water');
    await expect(still).toBeVisible();
    await expect(still.getByRole('button', { name: /^(Add|Remove) Still Water (to|from) Favourites$/ })).toBeVisible();
    await expect(still.getByRole('button', { name: 'More for Still Water' })).toBeVisible();
    await expect(still.locator('.length')).toBeHidden();
    expect(await css(still.locator('.names .link').first(), 'pointer-events')).toBe('none');
    // Nothing in the row spills out of it.
    const row = (await still.boundingBox())!;
    for (const part of await still.locator('.heart, .more').all()) {
      const box = (await part.boundingBox())!;
      expect(box.x + box.width).toBeLessThanOrEqual(row.x + row.width + 0.5);
    }
    await shot('rows-phone-light');
  } finally {
    await page.setViewportSize(DESKTOP);
  }
});

test('the sidebar is Mist; menus open on solid Cloud, or frosted with Panel Material › Frosted', async () => {
  await nav(page, 'Home').click();
  expect(await css(page.locator('nav.sidebar'), 'backdrop-filter')).toContain('blur(26px)');
  await openAlbum(page, 'Subsonic', 'Slow Tide');
  const bar = page.getByRole('region', { name: 'Now Playing' });
  const badge = bar.locator('button.badge');
  const menu = page.getByRole('menu', { name: 'Streaming Quality' });

  // Solid by default: nothing behind shows through.
  expect(await page.evaluate(() => document.documentElement.dataset.panelMaterial)).toBe('solid');
  await badge.click();
  await expect(menu).toBeVisible();
  expect(alphaOf(await css(menu, 'background-color'))).toBe(1);
  expect(await css(menu, 'backdrop-filter')).toBe('none');
  await shot('quality-solid-light');
  await page.evaluate(() => document.querySelector<HTMLElement>('[popover]:popover-open')?.hidePopover());

  // Frosted, from Settings › Appearance.
  await nav(page, 'Settings').click();
  await page.getByRole('tab', { name: 'Appearance' }).click();
  const frosted = page.getByRole('radiogroup', { name: 'Panel Material' }).getByRole('radio', { name: 'Frosted' });
  await frosted.check();
  expect(await page.evaluate(() => document.documentElement.dataset.panelMaterial)).toBe('frosted');
  // Tried on the whole page first (ADR-0046): kept with the bar's Keep.
  await keepLooks(page);
  await page.keyboard.press('Escape');
  await openAlbum(page, 'Subsonic', 'Slow Tide');
  await badge.click();
  await expect(menu).toBeVisible();
  expect(alphaOf(await css(menu, 'background-color'))).toBeCloseTo(0.9, 2);
  expect(await css(menu, 'backdrop-filter')).toContain('blur(32px)');
  await shot('quality-frosted-light');
  await setAppearance('dark');
  await shot('quality-frosted-dark');
  await setAppearance('light');
  await page.evaluate(() => document.querySelector<HTMLElement>('[popover]:popover-open')?.hidePopover());

  // Reduce Motion and Transparency keeps them solid, and the choice waits.
  await page.evaluate(() => (globalThis as any).jellyfesh.settings.update((d: any) => (d.reduce_effects = true)));
  try {
    expect(await page.evaluate(() => document.documentElement.dataset.panelMaterial)).toBe('solid');
    await badge.click();
    await expect(menu).toBeVisible();
    expect(alphaOf(await css(menu, 'background-color'))).toBe(1);
    await page.evaluate(() => document.querySelector<HTMLElement>('[popover]:popover-open')?.hidePopover());
    await nav(page, 'Settings').click();
    await expect(frosted).toBeDisabled();
    await expect(frosted).toBeChecked();
  } finally {
    await page.evaluate(() => (globalThis as any).jellyfesh.settings.update((d: any) => (d.reduce_effects = false)));
  }
  expect(await page.evaluate(() => document.documentElement.dataset.panelMaterial)).toBe('frosted');
  await page.getByRole('radiogroup', { name: 'Panel Material' }).getByRole('radio', { name: 'Solid' }).check();
  expect(await page.evaluate(() => document.documentElement.dataset.panelMaterial)).toBe('solid');
  await keepLooks(page);
});

test('Blurred Cover shows the cover itself behind Now Playing, toned for each appearance', async () => {
  await nav(page, 'Settings').click();
  await page.getByRole('tab', { name: 'Appearance' }).click();
  await page.getByRole('radio', { name: 'Blurred Cover' }).check();
  expect(await page.evaluate(() => (globalThis as any).jellyfesh.settings.value.style)).toBe('blurred_cover');
  await keepLooks(page);
  await openAlbum(page, 'Subsonic', 'Paper Lanterns');
  await page.getByRole('button', { name: 'Play Night Ferry' }).click();
  await waitPlaying(page, 'Night Ferry');
  await page.evaluate(() => (globalThis as any).jellyfesh.player.pause());
  await page.getByRole('button', { name: 'Open Now Playing' }).click();
  const nowPlaying = page.getByRole('dialog', { name: 'Now Playing' });
  await expect(nowPlaying).toBeVisible();
  const layer = nowPlaying.locator('.backdrop .layer.blurred').last();
  await expect(layer).toBeVisible();
  // Baked once per song (96 px on its long edge), drawn filling Now Playing.
  await expect.poll(() => layer.evaluate((img: HTMLImageElement) => img.complete && Math.max(img.naturalWidth, img.naturalHeight))).toBeLessThanOrEqual(96);
  const box = (await layer.boundingBox())!;
  expect(box.width).toBeGreaterThanOrEqual(1279);
  await page.waitForTimeout(800);
  await shot('np-blurred-cover-light');
  await setAppearance('dark');
  await page.waitForTimeout(400);
  await shot('np-blurred-cover-dark');
  await setAppearance('light');

  // Kept across a visit.
  await page.reload();
  await expect(page.getByRole('heading', { name: 'Home', level: 1 })).toBeVisible();
  expect(await page.evaluate(() => (globalThis as any).jellyfesh.surfaces.backdrop)).toBe('blurred_cover');
  // Misty and Artwork again.
  await page.evaluate(() => (globalThis as any).jellyfesh.surfaces.chooseBackdrop('misty'));
  expect(await page.evaluate(() => (globalThis as any).jellyfesh.settings.value.style)).toBe('misty');
  await page.evaluate(() => (globalThis as any).jellyfesh.surfaces.chooseBackdrop('artwork'));
  expect(await page.evaluate(() => (globalThis as any).jellyfesh.surfaces.backdrop)).toBe('artwork');
  // Tried, then kept (ADR-0046).
  await page.evaluate(() => (globalThis as any).jellyfesh.trial.keep());
  expect(await page.evaluate(() => (globalThis as any).jellyfesh.settings.savedValue.style)).toBe('artwork');
  if (SHOTS) {
    await nav(page, 'Settings').click();
    await page.getByRole('tab', { name: 'Appearance' }).click();
    const group = page.getByRole('region', { name: 'Transparency' }).or(page.locator('section[aria-labelledby="g-transparency"]'));
    await group.first().scrollIntoViewIfNeeded();
    await shot('settings-appearance-light');
  }
});

test('going back from an album focuses the card that opened it (PRI-06)', async () => {
  await nav(page, 'Home').click();
  const shelf = page.getByRole('region', { name: 'Subsonic' });
  await shelf.getByRole('button', { name: 'Open Albums' }).click();
  await page.getByRole('button', { name: 'Open Recently added' }).click();
  const card = page.getByRole('button', { name: 'Open Paper Lanterns' });
  // From the keyboard: Enter opens the album, Esc comes back to its card.
  await card.focus();
  await page.keyboard.press('Enter');
  await expect(page.getByRole('heading', { name: 'Paper Lanterns', level: 1 })).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(card).toBeFocused();
  // With the pointer and the browser's Back.
  await page.getByRole('button', { name: 'Open Slow Tide' }).click();
  await expect(page.getByRole('heading', { name: 'Slow Tide', level: 1 })).toBeVisible();
  await page.goBack();
  await expect(page.getByRole('button', { name: 'Open Slow Tide' })).toBeFocused();
  // A song row whose album link opened the album gets the focus back.
  await nav(page, 'Favourites').click();
  const songs = page.getByRole('region', { name: 'Subsonic' }).getByRole('group', { name: 'Songs' });
  await rowOf(songs, 'Still Water').locator('.album').getByRole('button', { name: 'Slow Tide' }).click();
  await expect(page.getByRole('heading', { name: 'Slow Tide', level: 1 })).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('heading', { name: 'Favourites', level: 1 })).toBeVisible();
  await expect(rowOf(page.getByRole('region', { name: 'Subsonic' }).getByRole('group', { name: 'Songs' }), 'Still Water').getByRole('button', { name: 'Play Still Water' })).toBeFocused();
});

test('a resize keeps the page, the search text and playback (PRI-04)', async () => {
  await openAlbum(page, 'Subsonic', 'Slow Tide');
  await page.getByRole('button', { name: 'Play Morning Harbour' }).click();
  await waitPlaying(page, 'Morning Harbour');
  await nav(page, 'Search').click();
  const field = page.getByRole('searchbox', { name: 'Search' });
  await field.fill('Lan');
  const before = await snapshot(page);
  for (const size of [{ width: 390, height: 844 }, { width: 860, height: 800 }, DESKTOP]) {
    await page.setViewportSize(size);
    await page.waitForTimeout(250);
    await expect(page.getByRole('searchbox', { name: 'Search' })).toHaveValue('Lan');
  }
  const after = await snapshot(page);
  expect(after.title).toBe(before.title);
  expect(after.playing).toBe(true);
  expect(after.positionMs).toBeGreaterThan(before.positionMs);
  // Now Playing's pane too.
  await page.getByRole('button', { name: 'Open Now Playing' }).click();
  const nowPlaying = page.getByRole('dialog', { name: 'Now Playing' });
  const queue = nowPlaying.getByRole('toolbar', { name: 'Now Playing views' }).getByRole('button', { name: 'Queue' });
  await queue.click();
  await page.setViewportSize({ width: 390, height: 844 });
  await page.waitForTimeout(250);
  await page.setViewportSize(DESKTOP);
  await expect(queue).toHaveAttribute('aria-pressed', 'true');
  await page.keyboard.press('Escape');
});

test('the player bar takes the rows’ heart and links; the capsule its heart', async () => {
  // Lanterns has no lyrics, so the line being sung never takes the second line's place.
  await openAlbum(page, 'Subsonic', 'Slow Tide');
  await page.getByRole('button', { name: 'Play Lanterns' }).click();
  await waitPlaying(page, 'Lanterns');
  await page.evaluate(() => (globalThis as any).jellyfesh.player.pause());
  const bar = page.getByRole('region', { name: 'Now Playing' });
  const add = 'Add Lanterns to Favourites';
  const remove = 'Remove Lanterns from Favourites';
  const heart = bar.getByRole('button', { name: new RegExp(`^(${add}|${remove})$`) });
  const before = await heart.getAttribute('aria-label');
  const after = before === add ? remove : add;
  await heart.click();
  await expect(bar.getByRole('button', { name: after })).toBeVisible();
  // The row agrees: it is the same heart.
  await expect(rowOf(page, 'Lanterns').getByRole('button', { name: after })).toBeVisible();
  // The names take no Tab stop, as in rows; both lines show their whole height.
  await expect(bar.locator('.names').getByRole('button', { name: 'Slow Tide' })).toHaveAttribute('tabindex', '-1');
  for (const line of [bar.locator('.first .title'), bar.locator('.first .names')]) {
    expect(await line.evaluate((e) => e.scrollHeight <= e.clientHeight + 1 && e.clientHeight >= 14)).toBe(true);
  }
  await shot('bar-heart-links-light');
  await setAppearance('dark');
  await shot('bar-heart-links-dark');
  await setAppearance('light');

  // The album and the artist open their pages and leave Now Playing closed.
  await nav(page, 'Home').click();
  await bar.locator('.names').getByRole('button', { name: 'Slow Tide' }).click();
  await expect(page.getByRole('heading', { name: 'Slow Tide', level: 1 })).toBeVisible();
  await expect(page.getByRole('dialog', { name: 'Now Playing' })).toBeHidden();
  await bar.locator('.names').getByRole('button', { name: 'Glass Harbour' }).click();
  await expect(page.getByRole('heading', { name: 'Glass Harbour', level: 1 })).toBeVisible();
  await expect(page.getByRole('dialog', { name: 'Now Playing' })).toBeHidden();
  // The rest of the artwork and lines opens Now Playing.
  await bar.getByRole('button', { name: 'Open Now Playing' }).click({ position: { x: 30, y: 34 } });
  await expect(page.getByRole('dialog', { name: 'Now Playing' })).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.getByRole('dialog', { name: 'Now Playing' })).toBeHidden();

  // The capsule: the heart between the title and play.
  await page.setViewportSize({ width: 390, height: 844 });
  try {
    const capsule = page.getByRole('region', { name: 'Now Playing' });
    const capsuleHeart = capsule.getByRole('button', { name: after });
    const playButton = capsule.locator('button.play');
    // Measured once the capsule has replaced the bar and laid itself out: the bar's title can
    // still match while the capsule takes its place, and then has no box, so the measurement is
    // retried until all three boxes are there and in order.
    await expect(capsuleHeart).toBeVisible();
    await expect(capsule.locator('.title')).toBeVisible();
    await expect(playButton).toBeVisible();
    await expect(async () => {
      const title = await capsule.locator('.title').boundingBox();
      const play = await playButton.boundingBox();
      const box = await capsuleHeart.boundingBox();
      expect(title && play && box, 'the title, the heart and play have their boxes').toBeTruthy();
      expect(box!.x).toBeGreaterThanOrEqual(title!.x + title!.width - 0.5);
      expect(box!.x + box!.width).toBeLessThanOrEqual(play!.x + 0.5);
    }).toPass({ timeout: 5000 });
    await shot('capsule-heart-light');
    await capsuleHeart.click();
    await expect(capsule.getByRole('button', { name: before! })).toBeVisible();
  } finally {
    await page.setViewportSize(DESKTOP);
  }
});

test('a 1.3 source plays as before with Master chosen, and offers no Master or Hi-Res', async () => {
  await page.evaluate(() => (globalThis as any).jellyfesh.settings.update((d: any) => (d.streaming_quality = 'master')));
  try {
    await openAlbum(page, 'Subsonic', 'Slow Tide');
    await page.getByRole('button', { name: 'Play Still Water' }).click();
    await waitPlaying(page, 'Still Water');
    const bar = page.getByRole('region', { name: 'Now Playing' });
    await bar.locator('button.badge').click();
    const menu = page.getByRole('menu', { name: 'Streaming Quality' });
    await expect(menu).toBeVisible();
    expect(await menu.getByRole('menuitemradio').allTextContents()).toEqual(['Auto', 'Lossless', 'High', 'Normal', 'Low']);
    await page.evaluate(() => document.querySelector<HTMLElement>('[popover]:popover-open')?.hidePopover());
    // Settings lists Master while it is chosen, and no Hi-Res: no source here offers either.
    await nav(page, 'Settings').click();
    await page.getByRole('tab', { name: 'Playback' }).click();
    expect(await page.locator('select#quality option').allTextContents()).toEqual(['Auto', 'Master', 'Lossless', 'High', 'Normal', 'Low']);
  } finally {
    await page.evaluate(() => (globalThis as any).jellyfesh.settings.update((d: any) => (d.streaming_quality = 'auto')));
  }
  expect(await page.locator('select#quality option').allTextContents()).toEqual(['Auto', 'Lossless', 'High', 'Normal', 'Low']);
});

test('below 1,100 px of bar the volume folds into its button, which opens it on the Panel Material', async () => {
  await openAlbum(page, 'Subsonic', 'Slow Tide');
  await page.getByRole('button', { name: 'Play Rope and Mast' }).click();
  await waitPlaying(page, 'Rope and Mast');
  await page.evaluate(() => (globalThis as any).jellyfesh.player.setVolume(0.5));
  const bar = page.getByRole('region', { name: 'Now Playing' });
  // A 1,280 px window's bar is 968 px wide.
  const button = bar.getByRole('button', { name: 'Volume', exact: true });
  await expect(button).toBeVisible();
  await button.click();
  const panel = page.getByRole('dialog', { name: 'Volume' });
  await expect(panel).toBeVisible();
  expect(alphaOf(await css(panel, 'background-color'))).toBe(1);
  await expect(panel.getByRole('slider', { name: 'Volume' })).toBeFocused();
  await page.keyboard.press('ArrowRight');
  expect(await page.evaluate(() => (globalThis as any).jellyfesh.player.volume)).toBeCloseTo(0.51, 2);
  await shot('bar-volume-popover-light');
  await page.keyboard.press('Escape');
  await expect(panel).toBeHidden();
  await expect(button).toBeFocused();
  // Scrolling over the button changes the volume by the keys' step.
  await button.hover();
  await page.mouse.wheel(0, -100);
  await expect.poll(() => page.evaluate(() => (globalThis as any).jellyfesh.player.volume)).toBeCloseTo(0.56, 2);
  await page.mouse.wheel(0, 200);
  await expect.poll(() => page.evaluate(() => (globalThis as any).jellyfesh.player.volume)).toBeCloseTo(0.46, 2);

  // A 1,000 px window: the mini player button steps out, and More opens the mini player.
  await page.setViewportSize({ width: 1000, height: 800 });
  try {
    await expect(bar.locator('.end .mini-player')).toBeHidden();
    await bar.getByRole('button', { name: 'More', exact: true }).click();
    await expect(page.getByRole('menu').getByRole('menuitem', { name: 'Open Mini Player' })).toBeVisible();
    await page.keyboard.press('Escape');
    await shot('bar-1000-light');
  } finally {
    await page.setViewportSize(DESKTOP);
  }
});

/** Signs in to the mock Subsonic server as `user` in an open sign-in sheet whose server is set. */
async function signInAs(user: string) {
  const sheet = page.getByRole('dialog', { name: 'Sign In to Subsonic' });
  await expect(sheet).toBeVisible();
  await sheet.getByRole('button', { name: 'Sign In', exact: true }).click();
  await sheet.getByLabel('User Name').fill(user);
  await sheet.getByLabel('Password').fill(PASSWORD);
  await sheet.getByRole('button', { name: 'Sign In', exact: true }).click();
  await expect(sheet.getByText(`Signed in as ${user}.`)).toBeVisible();
  await sheet.getByRole('button', { name: 'Done' }).click();
}

async function openSourcePage() {
  await nav(page, 'Sources').click();
  await page.getByRole('region', { name: 'Your Sources' }).getByRole('button', { name: /^Subsonic/ }).click();
  await expect(page.getByRole('heading', { name: 'Subsonic', level: 1 })).toBeVisible();
}

async function accountMenu(): Promise<string[]> {
  await page.getByRole('button', { name: 'Accounts' }).click();
  const menu = page.getByRole('menu');
  await expect(menu).toBeVisible();
  return menu.locator('button').evaluateAll((items) =>
    items.map((item) => `${item.textContent?.trim()}${item.getAttribute('aria-checked') === 'true' ? ' ✓' : ''}`),
  );
}

test('a source keeps several accounts: Add Account…, switching and signing out (ADR-0029 §1)', async () => {
  await openSourcePage();
  await expect(page.locator(SHOWN).getByText(`Signed in as ${USER}`)).toBeVisible();
  // Accounts sits with Browse at the header's end, not on its own between them and the title.
  await settled(page);
  const menuBox = (await page.getByRole('button', { name: 'Accounts' }).boundingBox())!;
  const browseBox = (await page.getByRole('button', { name: 'Browse', exact: true }).boundingBox())!;
  expect(browseBox.x - (menuBox.x + menuBox.width)).toBeGreaterThanOrEqual(0);
  expect(browseBox.x - (menuBox.x + menuBox.width)).toBeLessThan(16);
  // The page ends with what the source gives Jellyfesh (ADR-0029 §4).
  const offers = page.getByRole('region', { name: 'What Subsonic Gives Jellyfesh' });
  await expect(offers.getByRole('listitem').first()).toHaveText('Songs, albums, artists and playlists in Search');
  await expect(offers.getByRole('listitem', { name: 'Streaming up to Lossless' }).or(offers.getByText('Streaming up to Lossless'))).toBeVisible();
  if (SHOTS) {
    await offers.scrollIntoViewIfNeeded();
    await shot('source-offers-light');
  }
  expect(await accountMenu()).toEqual([`${USER} ✓`, 'Add Account…', 'Sign Out']);
  await page.getByRole('menu').getByRole('menuitem', { name: 'Add Account…' }).click();
  await signInAs(NEWCOMER);
  // The new account is active: its (empty) likes show, the first one's are kept.
  await expect(page.locator(SHOWN).getByText(`Signed in as ${NEWCOMER}`)).toBeVisible();
  expect(await accountMenu()).toEqual([USER, `${NEWCOMER} ✓`, 'Add Account…', 'Sign Out']);
  await page.keyboard.press('Escape');
  await nav(page, 'Favourites').click();
  await expect(page.getByText('Nothing liked in Subsonic yet.')).toBeVisible();
  if (SHOTS) await shot('accounts-favourites-newcomer-light');

  // Switching back shows the first account's likes again.
  await openSourcePage();
  await page.getByRole('button', { name: 'Accounts' }).click();
  await page.getByRole('menu').getByRole('menuitemcheckbox', { name: USER }).click();
  await expect(page.locator(SHOWN).getByText(`Signed in as ${USER}`)).toBeVisible();
  await nav(page, 'Favourites').click();
  const songs = page.getByRole('region', { name: 'Subsonic' }).getByRole('group', { name: 'Songs' });
  await expect(songs.getByRole('button', { name: 'Play Still Water', exact: true })).toBeVisible();

  // Settings › Sources lists both, the active one marked; kept across a reload (which reopens
  // Favourites, the place in the address).
  await page.reload();
  await expect(page.getByRole('heading', { name: 'Favourites', level: 1 })).toBeVisible();
  await nav(page, 'Settings').click();
  await page.getByRole('tab', { name: 'Sources' }).click();
  const card = sourceCard(page, 'Subsonic');
  const accounts = card.getByRole('list', { name: 'Accounts' });
  await expect(accounts.getByRole('button')).toHaveText([USER, NEWCOMER]);
  await expect(accounts.getByRole('button', { name: USER })).toHaveAttribute('aria-pressed', 'true');
  if (SHOTS) await shot('accounts-settings-light');
  // Signing out the active account makes the next one active; then only one is left.
  await card.getByRole('button', { name: 'Sign Out' }).click();
  await expect(card.getByText(`Signed in as ${NEWCOMER}`)).toBeVisible();
  await expect(card.getByRole('list', { name: 'Accounts' })).toHaveCount(0);
  // Signing in again with the same name replaces the older entry; the new one is active.
  await card.getByRole('button', { name: 'Add Account…' }).click();
  await signInAs(USER);
  await card.getByRole('button', { name: 'Add Account…' }).click();
  await signInAs(NEWCOMER);
  await expect(card.getByRole('list', { name: 'Accounts' }).getByRole('button')).toHaveText([USER, NEWCOMER]);
  await expect(card.getByRole('list', { name: 'Accounts' }).getByRole('button', { name: NEWCOMER })).toHaveAttribute('aria-pressed', 'true');
  // Signing it out leaves the first account, active.
  await card.getByRole('button', { name: 'Sign Out' }).click();
  await expect(card.getByText(`Signed in as ${USER}`)).toBeVisible();
});

