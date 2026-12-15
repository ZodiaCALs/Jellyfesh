// The welcome guide's sheet (ADR-0042; App.svelte draws it): it opens when the page opens while
// the guide has not been seen (`welcome_seen`, kept with the settings), and from Settings › About ›
// Welcome Guide…. Closing it, however it is closed, records that it has been seen.

import { opensAtStart } from '../welcome';
import type { Settings } from './settings.svelte';

class Welcome {
  /** The sheet is open. */
  open = $state(false);

  /** At the page's start: opens the guide unless it has been seen (or a test run keeps it shut). */
  start(settings: Settings, search: string) {
    if (opensAtStart(settings.value.welcome_seen, search)) this.open = true;
  }

  /** Settings › About › Welcome Guide…. */
  show() {
    this.open = true;
  }

  close(settings: Settings) {
    this.open = false;
    if (!settings.value.welcome_seen) settings.update((draft) => (draft.welcome_seen = true));
  }
}

export const welcome = new Welcome();
