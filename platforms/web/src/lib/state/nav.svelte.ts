// Where the person is: a place (Home, Albums, Artists, Songs, Playlists, Favourites, Search,
// Sources, Settings; docs/ui.md)
// with a stack of pages opened from it, and Now Playing over everything. Each step deeper is a
// browser history entry, so the Back button and gesture (and Esc) go back as in the apps.

import { tick } from 'svelte';
import type { Item } from '../core/types';
import { type Departure, endFlight, landOn, takeOff } from '../flight';
import { come, comeOneByOne, facing, plan } from '../motion';
import { listsAreFresh } from '../rows';

export type Tab = 'home' | 'foryou' | 'albums' | 'artists' | 'songs' | 'playlists' | 'favourites' | 'search' | 'sources' | 'settings';
/** The places the phones' Library tab switches between, in order. */
export const LIBRARY_PLACES: Tab[] = ['albums', 'artists', 'songs', 'playlists', 'favourites'];
/** The sections of Settings, in their order. */
export type SettingsSection = 'appearance' | 'playback' | 'library' | 'downloads' | 'sources' | 'extensions' | 'about';
export const SETTINGS_SECTIONS: SettingsSection[] = ['appearance', 'playback', 'library', 'downloads', 'sources', 'extensions', 'about'];
export type Route =
  | { view: Tab }
  /** A source's item; `songsListed` false for a playlist whose songs its service lists only in its
   *  own app (ADR-0024). */
  | { view: 'browse'; plugin: string; item: Item; songsListed?: boolean }
  /** A source's Discover page. */
  | { view: 'source'; plugin: string }
  /** A source's own folders (Browse on its Discover page). */
  | { view: 'root'; plugin: string }
  /** A Jellyfesh playlist (kept in this browser). */
  | { view: 'playlist'; id: number };
export type Pane = 'lyrics' | 'queue' | 'info' | 'comments';

/** How the page on screen came, for its movement (docs/ui.md, "Movement"). */
type Came =
  /** A place, or a page opened from a row or a name: from the side of the list of places it lies on. */
  | { how: 'place'; way: number }
  /** One place of the phones' Library tab after another: as the section of a panel. */
  | { how: 'section'; way: number }
  /** Out of its cover, which flies. */
  | { how: 'cover'; cover: Departure }
  /** The page underneath; the cover of the one that was closed flies back to the card it came from. */
  | { how: 'back'; cover: Departure | null };

/** The page that is shown, not the one before it on its way out. */
const PAGE = '.route:not([inert])';

function shownPage(): HTMLElement | null {
  return typeof document === 'undefined' ? null : document.querySelector<HTMLElement>(PAGE);
}

/** What covers fly in between two pages: the column that scrolls them. */
function column(): HTMLElement | null {
  return document.getElementById('main');
}

/** And to and from Now Playing: a layer over everything (App.svelte). */
function sky(): HTMLElement | null {
  return document.querySelector<HTMLElement>('[data-role="sky"]');
}

const TABS: Tab[] = ['home', 'foryou', 'albums', 'artists', 'songs', 'playlists', 'favourites', 'search', 'sources', 'settings'];

interface HistoryState {
  jf: true;
  depth: number;
  nowPlaying: boolean;
}

/** What a card or row that opens pages is known by (its data-return), the same for its page. */
export function itemKey(plugin: string, id: string): string {
  return `${plugin}\u001f${id}`;
}

/**
 * The card or row a page was opened from, to focus again when the page closes (Misty 1.2 PRI-06;
 * docs/ui.md, "Back to a gallery"): an item's, or a Jellyfesh playlist's card. `null` for pages no
 * card opens.
 */
export function returnKey(route: Route): string | null {
  if (route.view === 'browse') return itemKey(route.plugin, route.item.id);
  if (route.view === 'playlist') return itemKey('jellyfesh', `jellyfesh-playlist:${route.id}`);
  return null;
}

/** How long a page may take to show the card to focus (its rows can arrive after it opens). */
const REFOCUS_MS = 600;

function tabFromHash(): Tab {
  const hash = location.hash.replace(/^#\/?/, '').split('/')[0];
  return (TABS as string[]).includes(hash) ? (hash as Tab) : 'home';
}

function sectionFromHash(): SettingsSection {
  const [tab, section] = location.hash.replace(/^#\/?/, '').split('/');
  return tab === 'settings' && (SETTINGS_SECTIONS as string[]).includes(section) ? (section as SettingsSection) : 'appearance';
}

export class Nav {
  stack = $state.raw<Route[]>([{ view: 'home' }]);
  nowPlaying = $state(false);
  pane = $state<Pane>('lyrics');
  settingsSection = $state<SettingsSection>('appearance');
  /** Get Info's item, while its sheet is open. */
  info = $state.raw<{ plugin: string; item: Item } | null>(null);
  /** For each page, the card that opened the page above it, and the one after that card. */
  private returns = new WeakMap<Route, { key: string; nth: number; next: string | null }>();
  /** The Refresh of the page on screen (ADR-0044), which its shortcut key presses; its button sets it. */
  private refresher: (() => void) | null = null;
  /** What a page that loads from a source showed, and what it was of (`Sources.mark`). */
  private left = new WeakMap<Route, { mark: string; shown: unknown }>();
  /** The browser is going back to the results (openSearch). */
  private returning = false;
  /** The places in the order they are listed in (App.svelte): which way a page comes from. */
  order: Tab[] = TABS;
  /** The phones' tabs, where the library's places are one tab's sections. */
  tabbed = false;

  /**
   * Keeps what the page at `route` shows that its source gave, as long as the page is there or under others:
   * Back shows it at once, as it was left, and asks the source for nothing (Refresh does). `mark` is the
   * source's (`Sources.mark`).
   */
  keep(route: Route, mark: string, shown: unknown) {
    this.left.set(route, { mark, shown });
  }

  /** What `keep` has for a page that shows again; nothing once another account signed in, or the source went. */
  kept<T>(route: Route, mark: string): T | null {
    const left = this.left.get(route);
    return left?.mark === mark ? (left.shown as T) : null;
  }

  /** The page on screen's Refresh; returns what takes it away again when the page goes. */
  setRefresh(refresh: () => void): () => void {
    this.refresher = refresh;
    return () => {
      if (this.refresher === refresh) this.refresher = null;
    };
  }

  /** Refresh's key: presses the Refresh of the page on screen; false where it has none. */
  refreshPage(): boolean {
    this.refresher?.();
    return this.refresher !== null;
  }

  constructor() {
    this.stack = [{ view: tabFromHash() }];
    this.settingsSection = sectionFromHash();
    history.replaceState({ jf: true, depth: 0, nowPlaying: false } satisfies HistoryState, '');
    addEventListener('popstate', (event) => {
      /** The person is typing in the top bar's field, which keeps the focus. */
      const typing = this.returning;
      this.returning = false;
      const state = event.state as HistoryState | null;
      if (!state?.jf) {
        this.stack = [{ view: tabFromHash() }];
        this.nowPlaying = false;
        return;
      }
      if (state.depth < this.stack.length - 1) {
        // No cover goes back from under Now Playing.
        const hero = this.nowPlaying ? null : shownPage()?.querySelector<HTMLElement>('.hero-art');
        const cover = hero ? takeOff(hero) : null;
        this.change({ how: 'back', cover }, () => (this.stack = this.stack.slice(0, state.depth + 1)));
        if (!typing) void this.refocus(this.returns.get(this.route));
      }
      this.showNowPlaying(state.nowPlaying);
    });
  }

  /** Another page shows, and comes the way it does. */
  private change(came: Came, show: () => void) {
    const plain = came.how === 'place' || came.how === 'section';
    if (plain) endFlight();
    // Lists come in the first time they show, and not in a page whose cover flies.
    listsAreFresh(plain);
    show();
    // The page is there before the next frame, and so is its movement.
    void tick().then(() => this.arrive(came));
  }

  /** The page on screen has just come. */
  private arrive(came: Came) {
    const page = shownPage();
    if (!page) return;
    const { place, section, back, stage, rest } = plan();
    switch (came.how) {
      case 'place':
        come(page, facing(place.comes, came.way));
        return;
      case 'section':
        come(page, facing(section.comes, came.way));
        return;
      case 'back': {
        const card = this.cardOf(this.returns.get(this.route));
        if (landOn(came.cover, card?.querySelector<HTMLElement>('.cover') ?? null, column())) come(page, rest);
        else come(page, back.comes);
        return;
      }
      case 'cover':
        if (landOn(came.cover, page.querySelector<HTMLElement>('.hero-art'), column()) && stage) {
          // The cover's own page: its names and buttons one after another, and the rest at once.
          comeOneByOne(page.querySelectorAll('.head > .text > *'), stage.part, stage.step);
          for (const other of page.querySelectorAll('.page > :not(.head)')) come(other, rest);
        } else {
          come(page, place.comes);
        }
    }
  }

  /** The first page, as the app opens. */
  opened() {
    come(shownPage()!, plan().place.comes);
  }

  /** Which way a place lies from the one shown: 1 further down the list, -1 further up (or the same one). */
  private wayTo(tab: Tab): number {
    return this.order.indexOf(tab) > this.order.indexOf(this.place) ? 1 : -1;
  }

  get route(): Route {
    return this.stack[this.stack.length - 1];
  }

  get tab(): Tab {
    return this.stack[0].view as Tab;
  }

  /** The place the page on screen belongs to: the last one opened, as the top bar opens Search over the
   *  page it was typed on. */
  get place(): Tab {
    for (let at = this.stack.length - 1; at > 0; at -= 1) {
      const { view } = this.stack[at];
      if ((TABS as string[]).includes(view)) return view as Tab;
    }
    return this.tab;
  }

  /** Switches tabs (back to its root when it is the current one, and to its top when that shows already). */
  switchTab(tab: Tab) {
    if (this.stack.length === 1 && this.tab === tab) {
      column()?.scrollTo({ top: 0, behavior: plan().place.comes?.pace ? 'smooth' : 'auto' });
    } else {
      const sections = this.tabbed && this.stack.length === 1 && LIBRARY_PLACES.includes(this.tab) && LIBRARY_PLACES.includes(tab);
      this.change({ how: sections ? 'section' : 'place', way: this.wayTo(tab) }, () => (this.stack = [{ view: tab }]));
    }
    this.showNowPlaying(false);
    const hash = tab === 'settings' ? `#settings/${this.settingsSection}` : `#${tab}`;
    history.replaceState({ jf: true, depth: 0, nowPlaying: false } satisfies HistoryState, '', hash);
  }

  /** Opens Settings at a section ("Sources Settings…" opens Sources). */
  openSettings(section: SettingsSection) {
    this.settingsSection = section;
    this.switchTab('settings');
  }

  /** Shows another section of Settings. */
  showSection(section: SettingsSection) {
    this.settingsSection = section;
    if (this.tab === 'settings' && this.stack.length === 1) {
      history.replaceState(history.state, '', `#settings/${section}`);
    }
  }

  /** Opens a page on top of the current one. From a cover (`origin`), the cover flies into the new page's
   *  artwork. */
  open(route: Route, origin: HTMLElement | null = null) {
    this.remember(route);
    const cover = origin ? takeOff(origin) : null;
    this.change(cover ? { how: 'cover', cover } : { how: 'place', way: 1 }, () => (this.stack = [...this.stack, route]));
    this.showNowPlaying(false);
    history.pushState({ jf: true, depth: this.stack.length - 1, nowPlaying: false } satisfies HistoryState, '');
  }

  back() {
    if (this.nowPlaying || this.stack.length > 1) history.back();
  }

  /**
   * Shows Search with its results over the page on screen, as typing in the top bar's field does
   * (ADR-0050): Back and Esc then return to that page. From a page opened out of the results, the
   * results again.
   */
  openSearch() {
    let at = this.stack.length - 1;
    while (at >= 0 && this.stack[at].view !== 'search') at -= 1;
    if (at < 0) {
      this.open({ view: 'search' });
      return;
    }
    const over = this.stack.length - 1 - at;
    // The browser goes back a moment later; until then the next key typed asks for nothing more.
    if (over === 0 || this.returning) return;
    this.returning = true;
    history.go(-over);
  }

  /**
   * Leaves Search for the page it was opened over (Home, where it was opened by itself), as Esc in the
   * top bar's empty field does. False when Search is not on screen.
   */
  leaveSearch(): boolean {
    if (this.route.view !== 'search') return false;
    if (this.stack.length > 1) this.back();
    else this.switchTab('home');
    return true;
  }

  /**
   * Notes, on the page shown now, the card or row that opens `route` (the one in use, else the
   * card the page belongs to) and the one after it.
   */
  private remember(route: Route) {
    if (typeof document === 'undefined') return;
    const cards = [...document.querySelectorAll<HTMLElement>(`${PAGE} [data-return]`)];
    const active = document.activeElement?.closest<HTMLElement>('[data-return]') ?? null;
    const opener = active && cards.includes(active) ? active : null;
    const key = opener?.dataset.return ?? returnKey(route);
    if (!key) return;
    const same = cards.filter((card) => card.dataset.return === key);
    const nth = opener ? same.indexOf(opener) : 0;
    const at = cards.indexOf(same[nth] ?? same[0]);
    const next = at >= 0 ? (cards.slice(at + 1).find((card) => card.dataset.return !== key)?.dataset.return ?? null) : null;
    this.returns.set(this.route, { key, nth: Math.max(0, nth), next });
  }

  /** The card or row that opened the page above the one shown, while it is there. */
  private cardOf(target: { key: string; nth: number } | undefined): HTMLElement | null {
    if (!target) return null;
    const cards = document.querySelectorAll<HTMLElement>(`${PAGE} [data-return="${CSS.escape(target.key)}"]`);
    return cards[target.nth] ?? cards[0] ?? null;
  }

  /**
   * Back on a page: focuses the card that opened the page just closed, else the one after it, else
   * the page's title, and brings it into view. Its rows may come a moment after the page.
   */
  private async refocus(target: { key: string; nth: number; next: string | null } | undefined) {
    if (!target) return;
    await tick();
    const started = performance.now();
    const find = (): HTMLElement | null => {
      for (const [key, nth] of [[target.key, target.nth], [target.next, 0]] as const) {
        const card = key ? this.cardOf({ key, nth }) : null;
        const button = card?.querySelector<HTMLElement>('button:not([tabindex="-1"]):not(:disabled)');
        if (button) return button;
      }
      return null;
    };
    const attempt = () => {
      const found = find();
      if (found || performance.now() - started > REFOCUS_MS) {
        const element = found ?? document.querySelector<HTMLElement>(`${PAGE} h1`);
        if (!element) return;
        if (!found) element.tabIndex = -1;
        element.focus({ preventScroll: true });
        element.scrollIntoView({ block: 'nearest' });
        return;
      }
      requestAnimationFrame(attempt);
    };
    requestAnimationFrame(attempt);
  }

  /** Opens Now Playing. */
  openNowPlaying(pane?: Pane) {
    if (pane) this.pane = pane;
    if (this.nowPlaying) return;
    this.showNowPlaying(true);
    history.pushState({ jf: true, depth: this.stack.length - 1, nowPlaying: true } satisfies HistoryState, '');
  }

  closeNowPlaying() {
    if (!this.nowPlaying) return;
    if ((history.state as HistoryState | null)?.nowPlaying) history.back();
    else this.showNowPlaying(false);
  }

  /** Shows Now Playing or the page under it: its artwork flies out of the player, and back into it. */
  private showNowPlaying(shown: boolean) {
    if (shown === this.nowPlaying) return;
    const [player, stage] = ['.dock .art', '.np:not([inert]) .hero :is(.cover, .art)'];
    const cover = takeOff(document.querySelector<HTMLElement>(shown ? player : stage));
    this.nowPlaying = shown;
    if (cover) void tick().then(() => landOn(cover, document.querySelector<HTMLElement>(shown ? stage : player), sky()));
  }
}
