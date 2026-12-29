// The plugin guide's sheet (ADR-0048; App.svelte draws it): it is due at the page's start while the guide
// has not been seen (`plugin_guide_seen`, kept with the settings), and opens once nothing is in its way:
// after the opening animation, the welcome guide and any other sheet. Plugin Guide… in Settings opens it
// again. Closing it, however it is closed, records that it has been seen.

import { opensAtStart } from '../welcome';
import type { Settings } from './settings.svelte';

class PluginGuide {
  /** The sheet is open. */
  open = $state(false);
  /** It has not been seen, and opens as soon as it can. */
  due = $state(false);

  /** At the page's start (a test run asks for it with `&plugins`). */
  start(settings: Settings, search: string) {
    this.due = opensAtStart(settings.value.plugin_guide_seen, search, 'plugins');
  }

  /** Plugin Guide…, or its turn at the start. */
  show() {
    this.due = false;
    this.open = true;
  }

  close(settings: Settings) {
    this.open = false;
    if (!settings.value.plugin_guide_seen) settings.update((draft) => (draft.plugin_guide_seen = true));
  }
}

export const pluginGuide = new PluginGuide();
