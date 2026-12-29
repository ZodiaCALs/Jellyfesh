// Where the person is: a place (Home, Albums, Artists, Songs, Playlists, Favourites, Search,
// Sources, Settings; docs/ui.md)
// with a stack of pages opened from it, and Now Playing over everything. Each step deeper is a
// browser history entry, so the Back button and gesture (and Esc) go back as in the apps.

import { tick } from 'svelte';
import type { Item } from '../core/types';
import { picturesReady, runningViewTransition, viewTransition } from '../motion';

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
/** How the last page change happened, for its motion: deeper and tabs rise, back fades, and a page grown
 *  out of its cover is in its place at once. */
export type Motion = 'forward' | 'back' | 'grown';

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
  motion = $state<Motion>('forward');
  settingsSection = $state<SettingsSection>('appearance');
  /** Get Info's item, while its sheet is open. */
  info = $state.raw<{ plugin: string; item: Item } | null>(null);
  /** For each page, the card that opened the page above it, and the one after that card. */
  private returns = new WeakMap<Route, { key: string; nth: number; next: string | null }>();
  /** The Refresh of the page on screen (ADR-0044), which its shortcut key presses; its button sets it. */
  private refresher: (() => void) | null = null;
  /** The browser is going back to the results (openSearch). */
  private returning = false;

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
        this.motion = 'back';
        this.stack = this.stack.slice(0, state.depth + 1);
        if (!typing) void this.refocus(this.returns.get(this.route));
      }
      this.nowPlaying = state.nowPlaying;
    });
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

  /** Switches tabs (back to its root when it is the current one). */
  switchTab(tab: Tab) {
    this.motion = 'forward';
    this.stack = [{ view: tab }];
    this.nowPlaying = false;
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

  /**
   * Opens a page on top of the current one. From a cover (`origin`), where browsers have view
   * transitions, the cover grows into the new page's artwork while the rest crossfades.
   */
  open(route: Route, origin: HTMLElement | null = null) {
    this.remember(route);
    const go = (motion: Motion) => {
      this.motion = motion;
      this.stack = [...this.stack, route];
      this.nowPlaying = false;
      history.pushState({ jf: true, depth: this.stack.length - 1, nowPlaying: false } satisfies HistoryState, '');
    };
    if (!origin) {
      go('forward');
      return;
    }
    let target: HTMLElement | null = null;
    origin.style.viewTransitionName = 'item-art';
    void viewTransition('open-item', async () => {
      origin.style.viewTransitionName = '';
      // Without a transition (an older browser, Reduce Motion) it comes in as any other page.
      go(runningViewTransition() === 'open-item' ? 'grown' : 'forward');
      await tick();
      target = document.querySelector<HTMLElement>('.route .hero-art');
      if (target) target.style.viewTransitionName = 'item-art';
      await picturesReady(target);
    }).finally(() => {
      origin.style.viewTransitionName = '';
      if (target) target.style.viewTransitionName = '';
    });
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
    const cards = [...document.querySelectorAll<HTMLElement>('.route [data-return]')];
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
        if (!key) continue;
        const cards = document.querySelectorAll<HTMLElement>(`.route [data-return="${CSS.escape(key)}"]`);
        const card = cards[nth] ?? cards[0];
        const button = card?.querySelector<HTMLElement>('button:not([tabindex="-1"]):not(:disabled)');
        if (button) return button;
      }
      return null;
    };
    const attempt = () => {
      const found = find();
      if (found || performance.now() - started > REFOCUS_MS) {
        const element = found ?? document.querySelector<HTMLElement>('.route h1');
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

  /** Opens Now Playing; where browsers allow, its artwork grows out of the player's. */
  openNowPlaying(pane?: Pane) {
    if (pane) this.pane = pane;
    if (this.nowPlaying) return;
    void viewTransition('now-playing', async () => {
      // Twice in one frame opens once.
      if (this.nowPlaying) return;
      this.nowPlaying = true;
      history.pushState({ jf: true, depth: this.stack.length - 1, nowPlaying: true } satisfies HistoryState, '');
      await tick();
    });
  }

  closeNowPlaying() {
    if (!this.nowPlaying) return;
    if ((history.state as HistoryState | null)?.nowPlaying) history.back();
    else this.nowPlaying = false;
  }
}
