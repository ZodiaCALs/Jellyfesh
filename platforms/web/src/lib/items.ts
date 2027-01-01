// What the views do with items: queue entries, the rows' second line, links that open an item in
// its service, and the "More" menus. The library's items (`LIBRARY`) play as files; everything
// else as a source's tracks.

import type { App } from './app';
import { canDownload, startDownload } from './download';
import type { Item, ItemPage, NewEntry, Row, Saved } from './core/types';
import { gatherAll } from './gather';
import { t, tn } from './i18n/index.svelte';
import { CallError } from './plugins/host';
import { refusalText } from './state/collections.svelte';
import type { Listed } from './state/gathering.svelte';
import { LIBRARY, LIBRARY_ID } from './state/library.svelte';
import { sheets } from './state/sheets.svelte';
import { explain } from './state/sources.svelte';

/** One entry of a "More" menu. */
export interface MenuEntry {
  label: string;
  action: () => void;
  disabled?: boolean;
  /** A check item: whether it is on. */
  checked?: boolean;
}

/** Where Open in {Service} goes: the link the core filled in, and the plugin's name. */
export interface ItemLink {
  url: string;
  service: string;
}

/** The link that opens `item` in its service (API 1.1, docs/ui.md), or null. */
export function linkOf(app: App, plugin: string, item: Item): ItemLink | null {
  if (plugin === LIBRARY) return null;
  const source = app.sources.get(plugin);
  const url = source?.link(item) ?? null;
  return source && url ? { url, service: source.name } : null;
}

/** Opens an item's link in a new tab, which gets no hold on this page. */
export function openLink(url: string) {
  window.open(url, '_blank', 'noopener');
}

/** The Open in {Service} entry of a menu. */
function openInEntry(link: ItemLink): MenuEntry {
  return { label: t('Open in {service}', { service: link.service }), action: () => openLink(link.url) };
}

export function entryOf(plugin: string, item: Item): NewEntry {
  if (plugin === LIBRARY) return { kind: 'file', id: `${LIBRARY_ID}${item.id}` };
  return { kind: 'source', plugin, item };
}

/** A song as hearts and playlists keep it. */
export function savedOf(plugin: string, item: Item): Saved {
  return { plugin, item };
}

/** Songs kept by hearts and playlists (each with its own source) as queue entries, and where the
 *  one at `index` is among them. */
export function savedEntries(rows: Saved[], index?: number): { entries: NewEntry[]; start: number } {
  const playable = rows.map((row, i) => ({ row, i })).filter(({ row }) => row.item.kind === 'Track' && row.item.playable);
  const start = index === undefined ? 0 : Math.max(0, playable.findIndex(({ i }) => i === index));
  return { entries: playable.map(({ row }) => entryOf(row.plugin, row.item)), start };
}

/** Add to Favourites or Remove from Favourites, for a song. */
/** A song's heart: the song menu's Add to Favourites or Remove from Favourites, and the heart every
 *  song row shows (docs/ui.md, v0.0.10). It marks the song in Jellyfesh's favourites. */
export interface Heart {
  on: boolean;
  /** What the song menu and the row's tooltip say. */
  hint: string;
  /** What the row's button says, naming the song. */
  label: string;
  toggle: () => void;
}

export function heartOf(app: App, plugin: string, item: Item, toast: (text: string) => void): Heart {
  const on = app.collections.isFavorite(plugin, item.id);
  return {
    on,
    hint: on ? t('Remove from Favourites') : t('Add to Favourites'),
    label: on ? t('Remove {title} from Favourites', { title: item.title }) : t('Add {title} to Favourites', { title: item.title }),
    toggle: () => {
      try {
        app.collections.setFavorite(savedOf(plugin, item), !on);
      } catch (error) {
        toast(refusalText(error));
      }
    },
  };
}

export function heartEntry(app: App, plugin: string, item: Item, toast: (text: string) => void): MenuEntry {
  const heart = heartOf(app, plugin, item, toast);
  return { label: heart.hint, action: heart.toggle };
}

/** Add to Playlist…: picks a playlist for `songs`. */
export function addToPlaylistEntry(songs: () => Promise<Saved[]>, disabled = false): MenuEntry {
  return { label: t('Add to Playlist…'), disabled, action: () => (sheets.picking = { songs }) };
}

/** The tracks of a list as queue entries, and where `item` is among them. */
export function tracksFrom(plugin: string, items: Item[], item?: Item): { entries: NewEntry[]; start: number } {
  const tracks = items.filter((i) => i.kind === 'Track' && i.playable);
  const start = item ? Math.max(0, tracks.indexOf(item)) : 0;
  return { entries: tracks.map((i) => entryOf(plugin, i)), start };
}

export function secondary(item: Item): string {
  switch (item.kind) {
    case 'Track':
      return [item.artist ?? t('Unknown Artist'), item.album].filter(Boolean).join(' · ');
    case 'Album':
      return [item.artist, item.year?.toString()].filter(Boolean).join(' · ');
    case 'Artist':
      // None for an artist with no albums, only songs: not "0 albums".
      return item.child_count ? tn('{n} album', '{n} albums', item.child_count) : '';
    case 'Playlist':
      return item.child_count !== null ? tn('{n} song', '{n} songs', item.child_count) : '';
    default:
      return item.child_count !== null ? tn('{n} item', '{n} items', item.child_count) : '';
  }
}

/** The one line under a title in Home's compact rows (ADR-0050): who a song or an album is by, else
 *  what `secondary` counts. */
export function byLine(item: Item): string {
  return item.kind === 'Track' || item.kind === 'Album' ? (item.artist ?? t('Unknown Artist')) : secondary(item);
}

/** Whether a source's or the library's song is the one the player has. */
export function isCurrent(app: App, plugin: string, item: Item): boolean {
  const current = app.player.current;
  if (item.kind !== 'Track' || !current) return false;
  return plugin === LIBRARY
    ? current.kind === 'file' && current.id === `${LIBRARY_ID}${item.id}`
    : current.kind === 'source' && current.plugin === plugin && current.id === item.id;
}

/** What a row's main action is called: Play for a song, Open for the rest; a song that cannot play here
 *  but has a `link` opens in its service. */
export function mainLabel(item: Item, link: ItemLink | null): string {
  const title = item.title;
  if (link) return t('Open {title} in {service}', { title, service: link.service });
  return item.kind === 'Track' ? t('Play {title}', { title }) : t('Open {title}', { title });
}

/** A length in whole minutes (at least one), with hours from an hour on: "48 minutes", "1 hour 5 minutes". */
export function minutesText(ms: number): string {
  const minutes = Math.max(1, Math.round(ms / 60_000));
  const hours = Math.floor(minutes / 60);
  const rest = minutes % 60;
  const minutePart = tn('{n} minute', '{n} minutes', rest);
  if (hours === 0) return minutePart;
  const hourPart = tn('{n} hour', '{n} hours', hours);
  return rest === 0 ? hourPart : t('{hours} {minutes}', { hours: hourPart, minutes: minutePart });
}

/** The footer of a list of songs, after Apple Music: "12 songs, 48 minutes". */
export function summary(tracks: Item[]): string {
  const songs = tracks.filter((i) => i.kind === 'Track');
  const count = tn('{n} song', '{n} songs', songs.length);
  const ms = songs.reduce((sum, i) => sum + (i.duration_ms ?? 0), 0);
  return ms > 0 ? t('{songs}, {duration}', { songs: count, duration: minutesText(ms) }) : count;
}

function stub(kind: 'Album' | 'Artist', id: string, title: string, artist: string | null): Item {
  return {
    id,
    kind,
    title,
    artist,
    album: null,
    album_id: null,
    artist_id: null,
    duration_ms: null,
    track_number: null,
    disc_number: null,
    year: null,
    child_count: null,
    isrc: null,
    artwork: null,
    explicit: false,
    playable: true,
    unplayable: null,
  };
}

/** An artist known by its id and name, to browse (For You's Because You Played asks its page). */
export function artistNamed(id: string, name: string): Item {
  return stub('Artist', id, name, null);
}

export function albumOf(item: Item): Item | null {
  return item.album_id ? stub('Album', item.album_id, item.album ?? t('Unknown Album'), item.artist) : null;
}

export function artistOf(item: Item): Item | null {
  return item.artist_id ? stub('Artist', item.artist_id, item.artist ?? t('Unknown Artist'), null) : null;
}

/** Opens the song's album page, in the library or its source; `null` when it knows no album. */
export function goToAlbum(app: App, plugin: string, item: Item): (() => void) | null {
  const album = albumOf(item);
  return album ? () => app.nav.open({ view: 'browse', plugin, item: album }) : null;
}

/** Opens the item's artist page, in the library or its source; `null` when it knows no artist. */
export function goToArtist(app: App, plugin: string, item: Item): (() => void) | null {
  const artist = item.kind !== 'Artist' ? artistOf(item) : null;
  return artist ? () => app.nav.open({ view: 'browse', plugin, item: artist }) : null;
}

/** Go to Album, when the song knows its album. */
function albumEntry(app: App, plugin: string, item: Item): MenuEntry[] {
  const go = goToAlbum(app, plugin, item);
  return go ? [{ label: t('Go to Album'), action: go }] : [];
}

/** Go to Artist, when the item knows its artist. */
function artistEntry(app: App, plugin: string, item: Item): MenuEntry[] {
  const go = goToArtist(app, plugin, item);
  return go ? [{ label: t('Go to Artist'), action: go }] : [];
}

/** Go to Album, Go to Artist and Open in {Service} for a song, those it has. */
function songLinks(app: App, plugin: string, item: Item): MenuEntry[] {
  const link = linkOf(app, plugin, item);
  return [...albumEntry(app, plugin, item), ...artistEntry(app, plugin, item), ...(link ? [openInEntry(link)] : [])];
}

/**
 * The "More" menu of a row or page (docs/ui.md, "Song menu"): Play Next and Play Last (left out
 * with `queue: false`, for a page with nothing to play), Add to Playlist…, the heart (songs), Go to
 * Album, Go to Artist, Get Info, then Open in {Service} when the item has a link. `extra` comes
 * after Add to Playlist… (a playlist's own entries).
 */
export function itemMenu(
  app: App,
  plugin: string,
  item: Item,
  toast: (text: string) => void,
  { queue = true, extra = [] }: { queue?: boolean; extra?: MenuEntry[] } = {},
): MenuEntry[] {
  const menu: MenuEntry[] = [];
  if (item.kind === 'Track') {
    menu.push(
      {
        label: t('Play Next'),
        disabled: !item.playable,
        action: () => {
          app.player.enqueue([entryOf(plugin, item)], true);
          toast(t('Plays next'));
        },
      },
      {
        label: t('Play Last'),
        disabled: !item.playable,
        action: () => {
          app.player.enqueue([entryOf(plugin, item)], false);
          toast(t('Added to the queue'));
        },
      },
      addToPlaylistEntry(async () => [savedOf(plugin, item)]),
      ...extra,
      heartEntry(app, plugin, item, toast),
    );
    // Download (ADR-0025 §5): one file through the browser, from a source that allows it.
    if (canDownload(app, plugin, item)) menu.push({ label: t('Download'), action: () => startDownload(app, plugin, item, toast) });
    menu.push(...albumEntry(app, plugin, item));
  } else if (queue) {
    menu.push(
      { label: t('Play Next'), action: () => void queueContainer(app, plugin, item, true, toast) },
      { label: t('Play Last'), action: () => void queueContainer(app, plugin, item, false, toast) },
      addToPlaylistEntry(async () => (await songsOf(app, plugin, item)).map((song) => savedOf(plugin, song))),
      ...extra,
    );
  } else {
    menu.push(...extra);
  }
  menu.push(...artistEntry(app, plugin, item));
  if (offersInfo(app, plugin, item)) menu.push({ label: t('Get Info'), action: () => (app.nav.info = { plugin, item }) });
  const link = linkOf(app, plugin, item);
  if (link) menu.push(openInEntry(link));
  return menu;
}

/** Plays an album's or playlist's songs (`entries`, else the source's), from the first or shuffled. */
export async function playContainer(
  app: App,
  plugin: string,
  item: Item,
  toast: (text: string) => void,
  { entries, shuffle = false }: { entries?: () => NewEntry[]; shuffle?: boolean } = {},
) {
  // A source's album, artist or playlist shuffles whole: every page first (ADR-0044).
  const source = entries || plugin === LIBRARY ? undefined : app.sources.get(plugin);
  if (shuffle && source) {
    await playWhole(app, plugin, toast, (cursor, limit) => source.browse(item, cursor, limit), true, (album) => (cursor, limit) =>
      source.browse(album, cursor, limit),
    );
    return;
  }
  const list = entries ? entries() : await orSayWhy(toast, tracksOf(app, plugin, item));
  if (!list) return;
  if (list.length === 0) toast(t('Nothing here yet.'));
  else if (shuffle) app.player.shuffleEntries(list);
  else app.player.playEntries(list, 0);
}

/**
 * Plays a source's whole list (ADR-0044): every page gathered first (`pages`; an artist's albums'
 * songs through `albumPages`), with the gathering's notice, then shuffled or from the first song.
 * While the source is busy or out of reach, what came plays and the rest follows (ADR-0053). A list that
 * ends early says so in the notice; one of which nothing came says why. Nothing plays when Cancel or
 * another play stopped it.
 */
export async function playWhole(
  app: App,
  plugin: string,
  toast: (text: string) => void,
  pages: (cursor: string | null, limit: number) => Promise<ItemPage>,
  shuffle: boolean,
  albumPages?: (album: Item) => (cursor: string | null, limit: number) => Promise<ItemPage>,
) {
  const source = app.sources.get(plugin);
  let playing = false;
  /** The first songs that can play start the music, the others join them. */
  const add = (items: Item[]) => {
    const { entries } = tracksFrom(plugin, items);
    if (entries.length === 0) return;
    if (playing) app.player.arrive(entries);
    else app.player.playGathered(entries, shuffle);
    playing = true;
  };
  const listed: Listed = {
    service: source?.name ?? '',
    why: async (error) => {
      const said = await explain(error, source);
      // A plugin's own words do not say whose they are.
      return error instanceof CallError && error.kind === 'plugin' && source && said === source.say(error.message) ? `${source.name}: ${said}` : said;
    },
  };
  let gathered;
  try {
    gathered = await gatherAll(app.jf, pages, albumPages, shuffle, add, listed);
  } catch (error) {
    toast(await explain(error, source));
    return;
  }
  if (!gathered) return;
  add(gathered.items);
  if (!playing && !gathered.more) toast(t('Nothing here yet.'));
}

/**
 * A card's menu (docs/ui.md, "Rows and cards"), which its More button and a right-click open: Play
 * and Shuffle for an album or playlist, then its More entries (`more`, else the item's own: Play
 * Next, Play Last, Add to Playlist…, Go to Artist, Get Info, Open in {Service}). `entries` is what
 * Play and Shuffle play instead of the source's songs (a Jellyfesh playlist's).
 */
export function cardMenu(
  app: App,
  plugin: string,
  item: Item,
  toast: (text: string) => void,
  { entries, more }: { entries?: () => NewEntry[]; more?: () => MenuEntry[] } = {},
): MenuEntry[] {
  const rest = more ? more() : itemMenu(app, plugin, item, toast);
  if (item.kind !== 'Album' && item.kind !== 'Playlist') return rest;
  return [
    { label: t('Play'), action: () => void playContainer(app, plugin, item, toast, { entries }) },
    { label: t('Shuffle'), action: () => void playContainer(app, plugin, item, toast, { entries, shuffle: true }) },
    ...rest,
  ];
}

/** A queue entry's song for hearts and playlists (`Saved`): the library's as the catalogue lists it now. */
function songOf(app: App, row: Row): Saved | null {
  const saved = JSON.parse(app.core.saved(row.uid)) as Saved | null;
  return saved ? app.collections.current([saved])[0] : null;
}

/**
 * Go to Album, Go to Artist and Open in {Service} for a queue entry (Up Next, Now Playing): a
 * library song's album and artist; a source's song's, which the queue keeps (ADR-0027 §2), and its
 * link. A dropped file has none.
 */
export function rowLinks(app: App, row: Row): MenuEntry[] {
  if (row.kind === 'source') {
    const found = app.player.sourceItem(row);
    return found ? songLinks(app, found.plugin.id, found.item) : [];
  }
  const song = songOf(app, row);
  return song?.plugin === LIBRARY ? songLinks(app, LIBRARY, song.item) : [];
}

/** The song a queue entry plays, as the library or its source lists it; `null` for a dropped file. */
function listedSong(app: App, row: Row): { plugin: string; item: Item } | null {
  if (row.kind === 'source') {
    const found = app.player.sourceItem(row);
    return found ? { plugin: found.plugin.id, item: found.item } : null;
  }
  const song = songOf(app, row);
  return song?.plugin === LIBRARY ? song : null;
}

/** A name in Now Playing's line under the title (ADR-0038 §3): its text, and what choosing it does
 *  (`null` for plain text). */
export interface NamePiece {
  text: string;
  go: (() => void) | null;
}

/** The artist line in pieces, as jf-web gives them: each name with the id of the page it opens. */
interface ArtistPiece {
  text: string;
  artist: string | null;
}

/**
 * Now Playing's names for the song playing (ADR-0038 §3): the artist line in pieces and the album.
 * A library song's artists each open the library's artist page; a source's song's primary artist
 * opens the source's artist page when the source gave its id (plugins name no other), the rest of
 * the line is plain text; the album opens its page when the song knows it. A dropped file's names
 * are plain text. Choosing one closes Now Playing and opens the page; Back returns to it.
 */
export function nowPlayingNames(app: App, row: Row): { artists: NamePiece[]; album: NamePiece | null } {
  const song = listedSong(app, row);
  let pieces: ArtistPiece[];
  if (!song) pieces = row.artist ? [{ text: row.artist, artist: null }] : [];
  else if (song.plugin === LIBRARY) pieces = JSON.parse(app.library.catalogue.artist_pieces(song.item.id)) as ArtistPiece[];
  else pieces = JSON.parse(app.jf.source_artist_pieces(song.item.artist ?? undefined, song.item.artist_id ?? undefined)) as ArtistPiece[];
  // A library song the catalogue no longer has: its artist as plain text.
  if (pieces.length === 0 && row.artist) pieces = [{ text: row.artist, artist: null }];
  const artists = pieces.map(({ text, artist }) => ({
    text,
    go: song && artist ? () => app.nav.open({ view: 'browse', plugin: song.plugin, item: stub('Artist', artist, text, null) }) : null,
  }));
  const album = row.album ? { text: row.album, go: song ? goToAlbum(app, song.plugin, song.item) : null } : null;
  return { artists, album };
}

/**
 * The heart of the song playing, for the player bar and the capsule (docs/ui.md, "The player bar
 * takes the rows' heart and links"): the rows' heart, for any song but a dropped file.
 */
export function playingHeart(app: App, row: Row, toast: (text: string) => void): Heart | null {
  const song = songOf(app, row);
  return song ? heartOf(app, song.plugin, song.item, toast) : null;
}

/**
 * Open Mini Player or Close Mini Player for the player bar's More (where the browser has
 * picture-in-picture windows): the bar's own button steps out of narrow bars (docs/ui.md, "Room
 * for the title"), and its shortcut key does the same.
 */
export function miniPlayerEntries(app: App): MenuEntry[] {
  const window = app.miniPlayer;
  if (!window.supported) return [];
  return [{ label: window.shown ? t('Close Mini Player') : t('Open Mini Player'), action: () => void window.toggle() }];
}

/** The second line of the player bar: the artist and the album, each with the page it opens. */
export interface PlayingNames {
  artist: string;
  album: string | null;
  toArtist: (() => void) | null;
  toAlbum: (() => void) | null;
}

/**
 * The artist and the album of the song playing, with the pages they open in the library or the
 * song's source, as Go to Artist and Go to Album do (a dropped file opens none).
 */
export function playingNames(app: App, row: Row): PlayingNames {
  const song = listedSong(app, row);
  return {
    artist: row.artist ?? t('Unknown Artist'),
    album: row.album,
    toArtist: song ? goToArtist(app, song.plugin, song.item) : null,
    toAlbum: song && row.album ? goToAlbum(app, song.plugin, song.item) : null,
  };
}

/** Get Info is offered for songs, and for albums and artists the library or the source describes. */
function offersInfo(app: App, plugin: string, item: Item): boolean {
  if (item.kind === 'Track') return true;
  if (item.kind !== 'Album' && item.kind !== 'Artist') return false;
  return plugin !== LIBRARY && (app.sources.get(plugin)?.declares('Details') ?? false);
}

/**
 * Now Playing's and the player bar's "More": Add to Playlist… and the heart for the song playing
 * (a dropped file has neither), Go to Album, Go to Artist and Open in {Service} for a source's
 * song, the made lyrics' entries, then Desktop Lyrics. Going to a page closes Now Playing; Back
 * returns to it.
 */
export function nowPlayingMenu(app: App, row: Row | null, toast: (text: string) => void = () => {}): MenuEntry[] {
  const menu: MenuEntry[] = [];
  // The library's songs as the catalogue lists them now (with their album and artist).
  const song = row ? songOf(app, row) : null;
  if (song) menu.push(addToPlaylistEntry(async () => [song]), heartEntry(app, song.plugin, song.item, toast));
  if (row) menu.push(...rowLinks(app, row));
  // While Radio plays (ADR-0035): Stop Radio.
  if (app.radio.on) menu.push({ label: t('Stop Radio'), action: () => app.radio.stop() });
  // Made lyrics: Make Again, and Delete Made Lyrics (asks first, in Now Playing).
  if (row && app.aiLyrics.hasMade(row)) {
    menu.push(
      { label: t('Make Again'), action: () => void app.aiLyrics.make(row) },
      { label: t('Delete Made Lyrics'), action: () => (app.aiLyrics.deleting = row) },
    );
  }
  // At the end, as in the apps: the setting as a check item.
  if (row && app.desktopLyrics.supported) {
    menu.push({
      label: t('Desktop Lyrics'),
      checked: app.settings.value.desktop_lyrics && app.desktopLyrics.shown,
      action: () => void toggleDesktopLyrics(app),
    });
  }
  return menu;
}

/** Desktop Lyrics on or off, from a click or a key (the browser's rule for its window); shows the window
 *  when the setting is on without it. False where the browser has no such windows. */
export function toggleDesktopLyrics(app: App): boolean {
  if (!app.desktopLyrics.supported) return false;
  const on = app.settings.value.desktop_lyrics;
  if (on && !app.desktopLyrics.shown) void app.desktopLyrics.show();
  else app.settings.update((d) => (d.desktop_lyrics = !on));
  return true;
}

/** Every song in a container (first pages), for Play, Shuffle, Add to Playlist… and the queue commands.
 *  Throws why its source gives none, in words for the person. */
export async function songsOf(app: App, plugin: string, container: Item, limit = 500): Promise<Item[]> {
  if (plugin === LIBRARY) return app.library.browse(container).items.filter((i) => i.kind === 'Track');
  const source = app.sources.get(plugin);
  if (!source) return [];
  const songs: Item[] = [];
  let cursor: string | null = null;
  do {
    const page: ItemPage = await source.browse(container, cursor, 100).catch(async (error: unknown) => {
      throw new Error(await explain(error, source));
    });
    for (const item of page.items) if (item.kind === 'Track') songs.push(item);
    cursor = page.next;
  } while (cursor && songs.length < limit);
  return songs;
}

/** Every playable track in a container (first pages), as queue entries. */
export async function tracksOf(app: App, plugin: string, container: Item, limit = 500): Promise<NewEntry[]> {
  return (await songsOf(app, plugin, container, limit)).filter((i) => i.playable).map((i) => entryOf(plugin, i));
}

/** What `songs` comes to, or nothing once the message said why there are none. */
async function orSayWhy<T>(toast: (text: string) => void, songs: Promise<T>): Promise<T | null> {
  try {
    return await songs;
  } catch (error) {
    toast(error instanceof Error ? error.message : String(error));
    return null;
  }
}

async function queueContainer(app: App, plugin: string, item: Item, next: boolean, toast: (text: string) => void) {
  const entries = await orSayWhy(toast, tracksOf(app, plugin, item));
  if (!entries) return;
  app.player.enqueue(entries, next);
  toast(next ? t('Plays next') : t('Added to the queue'));
}
