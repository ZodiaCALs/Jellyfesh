// The app's places and its four views of them (src/lib/places.ts; docs/ui.md, "Navigation"): the
// default order, a customized look's, and what the top bar has room for.

import { describe, expect, it } from 'vitest';
import type { Place } from '../../src/lib/look';
import { barPlaces, FIELD, hasSearch, libraryPlaces, namesFit, phoneTabs, placeGroups, placesAt } from '../../src/lib/places';

const EVERY: Place[] = ['Home', 'Albums', 'Artists', 'Songs', 'Playlists', 'Favourites', 'Downloads', 'Search', 'Sources'];
const standard = { customized: false, sidebar: EVERY };
const customized = (...sidebar: Place[]) => ({ customized: true, sidebar });
const ids = (places: { id: string }[]) => places.map((place) => place.id);

describe('the places', () => {
  it('are the same in the sidebar, the rail and the top bar, but for Search', () => {
    expect(placeGroups(standard).map(ids)).toEqual([
      ['home', 'foryou', 'albums', 'artists', 'songs', 'playlists', 'favourites'],
      ['search', 'sources'],
    ]);
    expect(ids(barPlaces(standard))).toEqual(['home', 'foryou', 'albums', 'artists', 'songs', 'playlists', 'favourites', 'sources']);
    expect(hasSearch(standard)).toBe(true);
  });

  it('follow a customized look, in its order, without the web’s missing Downloads', () => {
    const look = customized('Search', 'Songs', 'Downloads', 'Home', 'Albums');
    expect(placeGroups(look).map(ids)).toEqual([['search', 'songs', 'home', 'albums']]);
    expect(ids(barPlaces(look))).toEqual(['songs', 'home', 'albums']);
    expect(ids(libraryPlaces(look))).toEqual(['songs', 'albums']);
  });

  it('may be without Search, and then the top bar has no field', () => {
    const look = customized('Home', 'Sources');
    expect(hasSearch(look)).toBe(false);
    expect(ids(barPlaces(look))).toEqual(['home', 'sources']);
    expect(placeGroups(customized())).toEqual([]);
  });

  it('are five tabs on a phone, the library one of them', () => {
    expect(phoneTabs(standard).map((tab) => tab.label)).toEqual(['Home', 'Library', 'Search', 'Sources', 'Settings']);
    expect(ids(libraryPlaces(standard))).toEqual(['albums', 'artists', 'songs', 'playlists', 'favourites']);
    expect(phoneTabs(customized('Sources', 'Songs', 'Albums')).map((tab) => tab.label)).toEqual(['Sources', 'Library', 'Settings']);
  });

  it('stand where the setting says in a wide window, and in tabs in a narrow one', () => {
    expect(placesAt(true, 'sidebar')).toBe('sidebar');
    expect(placesAt(true, 'top_bar')).toBe('top_bar');
    expect(placesAt(true, 'rail')).toBe('rail');
    expect(placesAt(false, 'top_bar')).toBe('tabs');
  });
});

describe('the top bar’s room', () => {
  it('keeps the names while the search field can still be narrower', () => {
    const named = 700;
    expect(namesFit(named + FIELD.gap + FIELD.widest, named, true)).toBe(true);
    expect(namesFit(named + FIELD.gap + FIELD.narrowest, named, true)).toBe(true);
    expect(namesFit(named + FIELD.gap + FIELD.narrowest - 1, named, true)).toBe(false);
  });

  it('is all the names’ without a field', () => {
    expect(namesFit(700, 700, false)).toBe(true);
    expect(namesFit(699, 700, false)).toBe(false);
  });
});
