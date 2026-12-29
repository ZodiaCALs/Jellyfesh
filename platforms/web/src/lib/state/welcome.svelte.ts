// The welcome guide's sheet (ADR-0042; App.svelte draws it): it is due when the page opens while the
// guide has not been seen (`welcome_seen`, kept with the settings), and opens after the opening
// animation; and from Settings › About › Welcome Guide…. Closing it, however it is closed, records that
// it has been seen.

import { opensAtStart } from '../welcome';
import type { Settings } from './settings.svelte';

class Welcome {
  /** The sheet is open. */
  open = $state(false);
  /** It has not been seen, and opens as soon as it can. */
  due = $state(false);

  /** At the page's start (a test run asks for it with `&welcome`). */
  start(settings: Settings, search: string) {
    this.due = opensAtStart(settings.value.welcome_seen, search);
  }

  /** Settings › About › Welcome Guide…, or its turn at the start. */
  show() {
    this.due = false;
    this.open = true;
  }

  close(settings: Settings) {
    this.open = false;
    if (!settings.value.welcome_seen) settings.update((draft) => (draft.welcome_seen = true));
  }
}

export const welcome = new Welcome();
