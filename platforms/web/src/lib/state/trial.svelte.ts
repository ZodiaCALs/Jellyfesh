// Trying looks (ADR-0046): Settings › Appearance and Customize's settings try a change on the whole
// page before it is kept. The settings hold the trial (jf-web's LookTrial, the core's rules); this
// is what the pages call: try, Keep (with the Pro sheet for a Pro look while Pro is off, kept once
// Pro comes on) and Undo, and the leaving rule (a page left without Keep undoes its trial). The
// snapshot is what the bar shows.

import type { Jf } from '../core/wasm';
import type { TrialSnapshot, WebSettings } from '../core/types';
import type { Plugin, PluginHost } from '../plugins/host';
import type { Look } from './look.svelte';
import { NO_TRIAL, type KeepOutcome, type Settings } from './settings.svelte';

/** What the trial needs of Jellyfesh Pro: whether it is on, its sheet, and its changes. */
export interface TrialPro {
  readonly active: boolean;
  sheet: boolean;
  onChange(listener: (active: boolean) => void): () => void;
}

/** Whether a plugin's settings are tried before they are kept: an appearance plugin's (Customize). */
export function triesSettings(plugin: { declares(capability: string): boolean }): boolean {
  return plugin.declares('Appearance');
}

/** The settings a plugin's form shows: the tried ones while the trial holds them, else `stored`. */
export function shownPluginSettings(trial: TrialSnapshot, plugin: string, stored: Record<string, unknown>): Record<string, unknown> {
  if (trial.active && trial.plugin === plugin && trial.plugin_settings_json) {
    return JSON.parse(trial.plugin_settings_json) as Record<string, unknown>;
  }
  return stored;
}

/** What the bar says under "Trying a new look.", or null when it is hidden. */
export function barNote(trial: TrialSnapshot): 'keep-or-undo' | 'needs-pro' | null {
  if (!trial.active) return null;
  return trial.needs_pro ? 'needs-pro' : 'keep-or-undo';
}

export class Trial {
  /** The trial as the bar shows it. */
  snapshot = $state<TrialSnapshot>(NO_TRIAL);

  constructor(
    private readonly jf: Jf,
    private readonly settings: Settings,
    private readonly pro: TrialPro,
    private readonly host: Pick<PluginHost, 'plugins'>,
    private readonly look: Pick<Look, 'adoptTried'> | null,
  ) {
    settings.onTrialChange(() => this.refresh());
    pro.onChange((active) => {
      // Keep chosen while it needed Pro: kept once a code turns Pro on.
      if (active && this.snapshot.keeping) void this.keep();
      else this.refresh();
    });
  }

  private refresh() {
    this.snapshot = this.settings.trialSnapshot(this.pro.active);
  }

  /** Tries the looks `change` makes. */
  trySettings(change: (draft: WebSettings) => void) {
    this.settings.tryLooks(change);
  }

  /** Tries an appearance plugin's settings, checked against its schema; throws why they do not fit. */
  async tryPlugin(plugin: Plugin, values: Record<string, unknown>) {
    if (!plugin.info) await plugin.verify();
    const info = plugin.info!;
    const checked = JSON.parse(
      this.jf.validate_settings(JSON.stringify(info.settings_schema), JSON.stringify(values), info.api_version),
    ) as Record<string, unknown>;
    this.settings.tryPluginSettings(plugin.id, checked, plugin.settings);
  }

  /**
   * Keep: saves the trial, the plugin's settings into the plugin. A Pro look while Pro is off opens
   * the Pro sheet instead, and is kept once Pro comes on.
   */
  async keep(): Promise<KeepOutcome> {
    // The look the plugin gave with the tried settings is its look from now on: no flicker back.
    this.look?.adoptTried(this.pro.active);
    const outcome = this.settings.keep(this.pro.active);
    if (outcome.kind === 'needs_pro') {
      this.pro.sheet = true;
    } else if (outcome.kind === 'save' && outcome.plugin) {
      const tried = outcome.plugin;
      await this.host.plugins.find((p) => p.id === tried.id)?.setSettings(tried.settings);
    }
    return outcome;
  }

  /** Undo: the saved looks again. */
  undo() {
    this.settings.undo();
  }

  /** The page that tried looks was left without Keep: they go. */
  leave() {
    if (this.settings.trialSnapshot(this.pro.active).active) this.undo();
  }
}
