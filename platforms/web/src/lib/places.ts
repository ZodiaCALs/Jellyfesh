// The places of the app, described once (docs/ui.md, "Navigation"; ADR-0050 §1): the sidebar, the icon
// rail, the top bar and the phones' tabs are four views of this. A customized look (ADR-0020) lists the
// places it shows, in its order, without groups. The web has no Downloads place (ADR-0025 §5). Pure, so
// it is unit tested.

import type { Navigation } from './core/types';
import { type Place, placesInOrder } from './look';
import type { Tab } from './state/nav.svelte';

/** A place as a view shows it: the page it opens, its name (a key of the translations) and its icon. */
export interface PlaceEntry {
  id: Tab;
  label: string;
  icon: string;
}

/** What the look says about the places. */
export interface PlacesLook {
  customized: boolean;
  sidebar: Place[];
}

const HOME: PlaceEntry = { id: 'home', label: 'Home', icon: 'home' };
const FOR_YOU: PlaceEntry = { id: 'foryou', label: 'For You', icon: 'spark' };
const SEARCH: PlaceEntry = { id: 'search', label: 'Search', icon: 'search' };
const SOURCES: PlaceEntry = { id: 'sources', label: 'Sources', icon: 'sources' };
/** The places of the library, in the order every app lists them. */
const LIBRARY = new Map<Place, PlaceEntry>([
  ['Albums', { id: 'albums', label: 'Albums', icon: 'album' }],
  ['Artists', { id: 'artists', label: 'Artists', icon: 'artist' }],
  ['Songs', { id: 'songs', label: 'Songs', icon: 'note' }],
  ['Playlists', { id: 'playlists', label: 'Playlists', icon: 'playlist' }],
  ['Favourites', { id: 'favourites', label: 'Favourites', icon: 'heart' }],
]);
const BY_PLACE = new Map<Place, PlaceEntry>([['Home', HOME], ...LIBRARY, ['Search', SEARCH], ['Sources', SOURCES]]);

/** Settings, at the foot of the panels, the end of the top bar and the last of the phones' tabs. */
export const SETTINGS: PlaceEntry = { id: 'settings', label: 'Settings', icon: 'settings' };

/** The places in the groups the sidebar and the rail show, with a line between two. */
export function placeGroups(look: PlacesLook): PlaceEntry[][] {
  if (!look.customized) return [[HOME, FOR_YOU, ...LIBRARY.values()], [SEARCH, SOURCES]];
  const chosen = placesInOrder(look.sidebar, BY_PLACE);
  return chosen.length > 0 ? [chosen] : [];
}

/** Whether Search is one of the places: the top bar shows its field then. */
export function hasSearch(look: PlacesLook): boolean {
  return placeGroups(look).some((group) => group.includes(SEARCH));
}

/** The places of the top bar: all but Search, which its field stands for. */
export function barPlaces(look: PlacesLook): PlaceEntry[] {
  return placeGroups(look)
    .flat()
    .filter((place) => place !== SEARCH);
}

/** The places the phones' Library tab switches between. */
export function libraryPlaces(look: PlacesLook): PlaceEntry[] {
  return look.customized ? placesInOrder(look.sidebar, LIBRARY) : [...LIBRARY.values()];
}

/** The phones' tabs: the library is one of them, as on Android, and Settings the last. */
export function phoneTabs(look: PlacesLook): PlaceEntry[] {
  const library: PlaceEntry = { id: 'albums', label: 'Library', icon: 'library' };
  const tabs = new Map<Place, PlaceEntry>([
    ['Home', HOME],
    ...[...LIBRARY.keys()].map((place): [Place, PlaceEntry] => [place, library]),
    ['Search', SEARCH],
    ['Sources', SOURCES],
  ]);
  return [...placesInOrder(look.sidebar, tabs), SETTINGS];
}

/** Where a window has the places: its tabs when it is narrow, else as the setting says. */
export type PlacesAt = 'tabs' | Navigation;

export function placesAt(wide: boolean, navigation: Navigation): PlacesAt {
  return wide ? navigation : 'tabs';
}

/** The widest and the narrowest the top bar's search field gets, and the room before it, px (as the
 *  Mac's; TopBar.svelte takes them from here). */
export const FIELD = { widest: 320, narrowest: 200, gap: 8 };

/**
 * Whether the top bar has room for the names of its places, `named` px wide with them, in the `room`
 * between the mark and the buttons at its end: the search field gives up width first, down to its
 * narrowest, then the names fold away, all at once.
 */
export function namesFit(room: number, named: number, field: boolean): boolean {
  return named + (field ? FIELD.gap + FIELD.narrowest : 0) <= room;
}
