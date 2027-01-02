// Builds the app's state once: the core, the plugin host, the player and the views' stores.

import { getContext, setContext } from 'svelte';
import { carryLyricsOver } from './carryOver';
import { loadCore, type Jf } from './core/wasm';
import { DownloadsFolder } from './downloads/folder.svelte';
import { language, setLanguage } from './i18n/index.svelte';
import { filesOfInput, type PickedFolder } from './library/folders';
import { openLibraryStore } from './library/store';
import { PluginHost } from './plugins/host';
import { openStore, type Store } from './plugins/storage';
import { Artworks } from './state/artwork';
import { Collections } from './state/collections.svelte';
import { DesktopLyricsWindow } from './state/desktopLyrics.svelte';
import { AiLyrics } from './state/aiLyrics.svelte';
import { AiSorting } from './state/aiSorting.svelte';
import { Look } from './state/look.svelte';
import { Pro } from './state/pro.svelte';
import { Radio } from './state/radio.svelte';
import { Files } from './state/files';
import { ForYou } from './state/forYou.svelte';
import { Library } from './state/library.svelte';
import { MiniPlayerWindow } from './state/miniPlayer.svelte';
import { Nav } from './state/nav.svelte';
import { Player } from './state/player.svelte';
import { Search } from './state/search.svelte';
import { Settings } from './state/settings.svelte';
import { SourceLibraries } from './state/sourceLibrary.svelte';
import { Sources } from './state/sources.svelte';
import { Surfaces } from './state/surfaces.svelte';
import { Theme } from './state/theme.svelte';
import { Trial } from './state/trial.svelte';

export interface App {
  jf: Jf;
  core: InstanceType<Jf['Core']>;
  store: Store;
  settings: Settings;
  theme: Theme;
  nav: Nav;
  sources: Sources;
  files: Files;
  library: Library;
  /** Hearts, Jellyfesh playlists and plays, kept in this browser. */
  collections: Collections;
  /** The sources' likes and playlists (API 1.3), for Favourites and Playlists. */
  sourceLibraries: SourceLibraries;
  artworks: Artworks;
  player: Player;
  search: Search;
  desktopLyrics: DesktopLyricsWindow;
  /** The mini player window (Document Picture-in-Picture, where the browser has it). */
  miniPlayer: MiniPlayerWindow;
  pro: Pro;
  look: Look;
  aiLyrics: AiLyrics;
  /** AI Sorting's groupings and the verdicts it remembers, kept in this browser (ADR-0030 §10). */
  aiSorting: AiSorting;
  /** The Panel Material and the Now Playing backdrop (Misty 1.2 settings). */
  surfaces: Surfaces;
  /** For You's shelves (ADR-0031 §2). */
  forYou: ForYou;
  /** The folder downloads are saved in, where the browser lets the person choose one (ADR-0034 §4). */
  downloads: DownloadsFolder;
  /** Radio: songs like the liked ones, from the library and the sources (ADR-0035). */
  radio: Radio;
  /** Looks tried on the whole page before they are kept (ADR-0046). */
  trial: Trial;
}

const KEY = Symbol('jellyfesh');

/** A folder picked with `<input webkitdirectory>`, where the browser keeps no folders. */
function pickWithInput(): Promise<PickedFolder | null> {
  return new Promise((resolve) => {
    const input = document.createElement('input');
    input.type = 'file';
    input.webkitdirectory = true;
    input.multiple = true;
    input.hidden = true;
    input.dataset.role = 'folder-picker';
    document.body.append(input);
    const finish = (picked: PickedFolder | null) => {
      input.remove();
      resolve(picked);
    };
    input.addEventListener('change', () => finish(filesOfInput(input.files ?? [])), { once: true });
    input.addEventListener('cancel', () => finish(null), { once: true });
    input.click();
  });
}

export async function createApp(): Promise<App> {
  const jf = await loadCore();
  jf.start();
  const seed = crypto.getRandomValues(new Uint32Array(2));
  const core = new jf.Core(seed[0], seed[1]);
  const settings = new Settings(core, jf.LookTrial);
  const [store, libraryStore] = await Promise.all([openStore(), openLibraryStore(), setLanguage(settings.value.language)]);
  const theme = new Theme(jf, settings.value);
  const surfaces = new Surfaces(settings);
  const host = new PluginHost(jf, store);
  host.speak(language());
  const sources = new Sources(jf, host);
  const files = new Files(jf, core);
  const library = new Library(jf, core, libraryStore, pickWithInput);
  files.attach(library);
  const collections = new Collections(jf, libraryStore, (keys) => library.tracksByKey(keys));
  const sourceLibraries = new SourceLibraries(jf, sources, libraryStore);
  const artworks = new Artworks();
  const downloads = new DownloadsFolder();
  const player = new Player(jf, core, sources, files, theme, artworks, settings.value);
  // Every play that ends counts or is a skip (the core decides); Recently Played and Most Played
  // come from them. Dropped files are kept nowhere.
  player.onPlayed = (play) => {
    if (play.saved) collections.recordPlay(play.saved, play.started_ms, play.counted);
  };
  const search = new Search(jf, sources, library);
  const nav = new Nav();
  const desktopLyrics = new DesktopLyricsWindow();
  const miniPlayer = new MiniPlayerWindow();
  const pro = new Pro(jf, store);
  host.proActive = pro.active;
  pro.onChange((active) => {
    host.proActive = active;
  });
  const look = new Look(jf, host, pro, settings);
  const trial = new Trial(jf, settings, pro, host, look);
  // Settings tried for a plugin that went: the saved settings win (ADR-0046).
  host.onChange(() => {
    const tried = settings.triedPlugin();
    if (tried && !host.plugins.some((p) => p.id === tried.id)) settings.pluginSettingsSaved(tried.id);
  });
  const aiLyrics = new AiLyrics(jf, host, pro, player);
  const aiSorting = new AiSorting(jf, host, pro, store, collections, library, files, aiLyrics);
  look.onChange((value) => theme.setGlass(value.glass, value.glass_recipe));
  settings.onChange((value) => {
    theme.setSettings(value);
    player.applySettings(value);
    void setLanguage(value.language).then(() => host.speak(language()));
    desktopLyrics.follow(value.desktop_lyrics);
  });
  await Promise.all([sources.init(), library.init().then(() => collections.init()), aiSorting.init()]);
  await carryLyricsOver(jf, store, settings, (plugin) => host.get(plugin)?.state.settings);
  await sourceLibraries.init();
  const forYou = new ForYou(jf, store, sources, library, collections);
  await forYou.init();
  sources.onAccountChange = (plugin, from, to, gone) => {
    sourceLibraries.accountChanged(plugin, from, to, gone);
    forYou.accountChanged(plugin.id, gone);
  };
  const radio = new Radio(jf, player, sources, library, collections, sourceLibraries, () => settings.value.radio_explore);
  player.restore();
  radio.restore();
  const app: App = {
    jf,
    core,
    store,
    settings,
    theme,
    nav,
    sources,
    files,
    library,
    collections,
    sourceLibraries,
    artworks,
    player,
    search,
    desktopLyrics,
    miniPlayer,
    pro,
    look,
    aiLyrics,
    aiSorting,
    surfaces,
    forYou,
    downloads,
    radio,
    trial,
  };
  desktopLyrics.attach(app);
  miniPlayer.attach(app);
  // The visit's check of a Pro code (ADR-0032 §3): in the background, never waited for.
  void pro.start();
  void look.refresh();
  void aiLyrics.refresh();
  void aiSorting.refresh();
  if (new URLSearchParams(location.search).has('e2e')) {
    // A handle for the end-to-end tests (gap measurement, state checks); only with ?e2e. The
    // aurora's drift stands still there, so screenshots and motion counts do not depend on time.
    (globalThis as unknown as { jellyfesh: App }).jellyfesh = app;
    document.documentElement.dataset.ambient = 'still';
  }
  return app;
}

export function provideApp(app: App) {
  setContext(KEY, app);
}

export function useApp(): App {
  return getContext<App>(KEY);
}
