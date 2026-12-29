// What the shortcut keys do in Jellyfesh Web (docs/shortcut-keys.md; ADR-0052). The commands and their
// keys are the core's (the look's `shortcuts`); this has their names and carries each one out. Every
// command of the list does something here, also the ones without a key: a person can give them one.

import type { App } from './app';
import type { ShortcutCommand } from './core/types';
import { pt, t } from './i18n/index.svelte';
import { playingHeart, toggleDesktopLyrics } from './items';
import { toggleTranslations } from './nowPlaying';
import type { Tab } from './state/nav.svelte';
import { toast } from './state/toast.svelte';

/** A command's name, as Customize's settings call it. */
export function commandName(command: ShortcutCommand): string {
  switch (command) {
    case 'play_pause':
      return t('Play or Pause');
    case 'stop':
      return t('Stop');
    case 'next':
      return t('Next Song');
    case 'previous':
      return t('Previous Song');
    case 'skip_forward':
      return t('Skip Forward 5 Seconds');
    case 'skip_back':
      return t('Skip Back 5 Seconds');
    case 'volume_up':
      return t('Volume Up');
    case 'volume_down':
      return t('Volume Down');
    case 'mute':
      return t('Mute');
    case 'shuffle':
      return t('Shuffle');
    case 'repeat':
      return t('Repeat');
    case 'like':
      return pt('shortcut', 'Add to Favourites');
    case 'now_playing':
      return t('Now Playing');
    case 'lyrics':
      return t('Lyrics');
    case 'queue':
      return t('Queue');
    case 'translations':
      return t('Show Translations');
    case 'desktop_lyrics':
      return t('Desktop Lyrics');
    case 'mini_player':
      return t('Open Mini Player');
    case 'refresh':
      return t('Refresh');
    case 'home':
      return t('Home');
    case 'for_you':
      return t('For You');
    case 'albums':
      return t('Albums');
    case 'artists':
      return t('Artists');
    case 'songs':
      return t('Songs');
    case 'playlists':
      return t('Playlists');
    case 'favourites':
      return t('Favourites');
    case 'search':
      return t('Search');
    case 'sources':
      return t('Sources');
    case 'settings':
      return t('Settings');
    case 'back':
      return t('Back');
  }
}

/** The commands a held key goes on with; the others act once for each press. */
const HELD: ReadonlySet<ShortcutCommand> = new Set(['skip_forward', 'skip_back', 'volume_up', 'volume_down']);

export function repeats(command: ShortcutCommand): boolean {
  return HELD.has(command);
}

/** How far Skip Forward and Skip Back go, ms. */
const SKIP_MS = 5000;

/**
 * Carries `command` out; false when there was nothing to do, and the key is left to the browser. `search`
 * goes to Search (the top bar's field, or its page); `covered`: a sheet lies over the page.
 */
export function runCommand(app: App, command: ShortcutCommand, page: { search: () => void; covered: boolean }): boolean {
  const { player, nav } = app;
  const go = (place: Tab) => {
    nav.closeNowPlaying();
    nav.switchTab(place);
    return true;
  };
  switch (command) {
    case 'play_pause':
      player.toggle();
      return true;
    case 'stop':
      if (!player.current) return false;
      player.stop();
      return true;
    case 'next':
      player.next();
      return true;
    case 'previous':
      player.previous();
      return true;
    case 'skip_forward':
    case 'skip_back':
      if (!player.current) return false;
      player.seek(player.positionMs + (command === 'skip_forward' ? SKIP_MS : -SKIP_MS));
      return true;
    case 'volume_up':
      player.stepVolume(1);
      return true;
    case 'volume_down':
      player.stepVolume(-1);
      return true;
    case 'mute':
      player.setMuted(!player.muted);
      return true;
    case 'shuffle':
      player.setShuffle(!player.queue.shuffle);
      return true;
    case 'repeat':
      player.cycleRepeat();
      return true;
    case 'like': {
      const heart = player.current ? playingHeart(app, player.current, toast) : null;
      heart?.toggle();
      return heart !== null;
    }
    case 'now_playing':
      if (nav.nowPlaying) nav.closeNowPlaying();
      else nav.openNowPlaying();
      return true;
    case 'lyrics':
    case 'queue':
      // Over the page, or another view of Now Playing while it is open.
      nav.openNowPlaying(command);
      return true;
    case 'translations':
      return toggleTranslations(app);
    case 'desktop_lyrics':
      return toggleDesktopLyrics(app);
    case 'mini_player':
      // Where the browser has no picture-in-picture windows the key does nothing, here or in the browser.
      if (app.miniPlayer.supported) void app.miniPlayer.toggle();
      return true;
    case 'refresh':
      return nav.refreshPage();
    case 'for_you':
      return go('foryou');
    case 'home':
    case 'albums':
    case 'artists':
    case 'songs':
    case 'playlists':
    case 'favourites':
    case 'sources':
    case 'settings':
      return go(command);
    case 'search':
      page.search();
      return true;
    case 'back':
      // Now Playing first, then the page; a sheet over the page has its own way out.
      if (nav.nowPlaying) nav.closeNowPlaying();
      else if (nav.stack.length > 1 && !page.covered) nav.back();
      else return false;
      return true;
  }
}
