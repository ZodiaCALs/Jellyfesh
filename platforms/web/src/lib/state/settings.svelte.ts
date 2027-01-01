// The person's preferences: kept in this browser (localStorage, nothing secret), normalised by the
// core (jf_web::settings) every time they change, as the apps' Settings does. From the v0.1.1
// hotfix the looks can be tried before they are kept (ADR-0046): a trial (jf-web's LookTrial, the
// core's rules) lays the tried looks over the saved settings, `value` shows them, and only Keep
// saves them; nothing tried is ever written to localStorage.

import type { Jf } from '../core/wasm';
import type { TrialSnapshot, TrialUnlocks, WebSettings } from '../core/types';

const KEY = 'jf.settings';

/** What Keep did: nothing was tried; it needs Pro (nothing saved); or it saved, with the appearance
 *  plugin's tried settings for the plugin to store. */
export type KeepOutcome =
  | { kind: 'nothing' }
  | { kind: 'needs_pro' }
  | { kind: 'save'; plugin: { id: string; settings: Record<string, unknown> } | null };

/** What a trial shows without Pro while nothing is tried: nothing. */
export const NO_UNLOCKS: TrialUnlocks = { glass_style: false, backdrop: false, lyrics_weight: false, lyrics_colour: false };

/** The trial of no look. */
export const NO_TRIAL: TrialSnapshot = {
  active: false,
  changes: [],
  plugin: null,
  plugin_settings_json: null,
  needs_pro: false,
  keeping: false,
};

export class Settings {
  /** The settings as the page shows them: the saved ones, with the tried looks while a trial is on. */
  value = $state<WebSettings>() as WebSettings;
  /** The settings of who changed none. */
  readonly defaults: WebSettings;
  /** The saved settings. */
  private saved: WebSettings;
  private readonly trial: InstanceType<Jf['LookTrial']>;
  private listeners = new Set<(settings: WebSettings) => void>();
  private trialListeners = new Set<() => void>();

  constructor(
    private readonly core: InstanceType<Jf['Core']>,
    LookTrial: Jf['LookTrial'],
  ) {
    let stored: string | null = null;
    try {
      stored = localStorage.getItem(KEY);
    } catch {
      // Storage blocked: defaults for this visit.
    }
    this.defaults = JSON.parse(core.settings()) as WebSettings;
    let value = this.defaults;
    if (stored) {
      try {
        value = JSON.parse(core.set_settings(stored));
      } catch {
        // Unreadable: defaults.
      }
    }
    this.saved = value;
    this.value = value;
    this.trial = new LookTrial();
  }

  /** The saved settings, without tried looks. */
  get savedValue(): WebSettings {
    return this.saved;
  }

  /**
   * Changes the settings through `change`, normalised by the core, then saves them. While looks are
   * tried, the looks `change` touches join the trial (the draft shows the tried ones) and the rest
   * is saved: Reduce Motion and Transparency, the language and every setting not about looks apply
   * at once.
   */
  update(change: (draft: WebSettings) => void) {
    const draft = this.draft();
    change(draft);
    const text = this.trial.active() ? this.trial.beside(JSON.stringify(this.saved), JSON.stringify(draft)) : JSON.stringify(draft);
    this.save(JSON.parse(this.core.set_settings(text)));
    this.trialChanged();
  }

  /** Tries the looks `change` makes (ADR-0046): the page shows them, nothing is saved. */
  tryLooks(change: (draft: WebSettings) => void) {
    const draft = this.draft();
    change(draft);
    this.trial.try_settings(JSON.stringify(this.saved), JSON.stringify(draft));
    this.show();
    this.trialChanged();
  }

  /** Tries an appearance plugin's settings (checked against its schema) beside its stored ones. */
  tryPluginSettings(id: string, settings: Record<string, unknown>, stored: Record<string, unknown>) {
    this.trial.try_plugin(id, JSON.stringify(settings), JSON.stringify(stored));
    this.trialChanged();
  }

  /** The plugin's settings were saved some other way, or it went: the saved ones win. */
  pluginSettingsSaved(id: string) {
    if (!this.trial.active()) return;
    this.trial.plugin_saved(id);
    this.show();
    this.trialChanged();
  }

  /**
   * Keep: saves the tried looks, and hands back the plugin's tried settings for the plugin to store.
   * A trial of a Pro look while Pro is off saves nothing: `needs_pro` (open the Pro sheet; keep
   * again once Pro is active).
   */
  keep(pro: boolean): KeepOutcome {
    const answer = JSON.parse(this.trial.keep(JSON.stringify(this.saved), pro)) as
      | { kind: 'nothing' | 'needs_pro' }
      | { kind: 'save'; settings: WebSettings; plugin: { id: string; settings: Record<string, unknown> } | null };
    if (answer.kind === 'save') {
      this.save(answer.settings);
      this.trialChanged();
      return { kind: 'save', plugin: answer.plugin };
    }
    this.trialChanged();
    return answer;
  }

  /** Undo: the saved looks again. */
  undo() {
    if (!this.trial.active()) return;
    this.trial.undo();
    this.show();
    this.trialChanged();
  }

  /** The trial as the page shows it, for Pro as it is. */
  trialSnapshot(pro: boolean): TrialSnapshot {
    return this.trial.active() ? (JSON.parse(this.trial.snapshot(JSON.stringify(this.saved), pro)) as TrialSnapshot) : NO_TRIAL;
  }

  /** What the trial shows without Pro (the look's inputs). */
  trialUnlocks(): TrialUnlocks {
    return this.trial.active() ? (JSON.parse(this.trial.unlocks(JSON.stringify(this.saved))) as TrialUnlocks) : NO_UNLOCKS;
  }

  /** The appearance plugin's tried settings, or null. */
  triedPlugin(): { id: string; settings: Record<string, unknown> } | null {
    const text = this.trial.tried_plugin();
    return text ? (JSON.parse(text) as { id: string; settings: Record<string, unknown> }) : null;
  }

  onChange(listener: (settings: WebSettings) => void): () => void {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }

  /** Calls `listener` whenever the trial changes (a try, Keep, Undo, a change beside it). */
  onTrialChange(listener: () => void): () => void {
    this.trialListeners.add(listener);
    return () => this.trialListeners.delete(listener);
  }

  /** A copy of the settings shown, to change (never the saved settings themselves: server-side
   *  rendering and the unit tests have no state proxies, so `$state.snapshot` hands back `value`). */
  private draft(): WebSettings {
    return JSON.parse(JSON.stringify(this.value)) as WebSettings;
  }

  /** Keeps `value` as the saved settings (never the tried looks), and shows them. */
  private save(value: WebSettings) {
    this.saved = value;
    try {
      localStorage.setItem(KEY, JSON.stringify(value));
    } catch {
      // Kept for this visit only.
    }
    this.show();
  }

  /** Shows the saved settings with the tried looks, and tells the listeners. */
  private show() {
    this.value = this.trial.active() ? (JSON.parse(this.trial.shown(JSON.stringify(this.saved))) as WebSettings) : this.saved;
    for (const listener of this.listeners) listener(this.value);
  }

  private trialChanged() {
    for (const listener of this.trialListeners) listener();
  }
}
