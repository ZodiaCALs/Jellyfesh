// Trying looks in Jellyfesh Web (ADR-0046), with the page's own core (jf-web's LookTrial): a try
// shows on the page and saves nothing, a change beside it saves what is not a look, Undo brings the
// saved looks back, Keep saves them, and a Pro look waits for Pro (the Pro sheet opens) and is kept
// once Pro comes on. Customize's settings are tried too, and kept into the plugin.

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import * as jf from '../../generated/wasm/jf_web.js';
import type { Jf } from '../../src/lib/core/wasm';
import type { Plugin } from '../../src/lib/plugins/host';
import { NO_TRIAL, Settings } from '../../src/lib/state/settings.svelte';
import { barNote, shownPluginSettings, Trial, triesSettings, type TrialPro } from '../../src/lib/state/trial.svelte';

beforeAll(() => {
  const wasm = fileURLToPath(new URL('../../generated/wasm/jf_web_bg.wasm', import.meta.url));
  jf.initSync({ module: readFileSync(wasm) });
});

/** Pro as the trial sees it: on or off, its sheet, and its listeners. */
function proOf(active: boolean): TrialPro & { set(on: boolean): void } {
  const listeners = new Set<(active: boolean) => void>();
  return {
    active,
    sheet: false,
    onChange(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    set(on: boolean) {
      (this as { active: boolean }).active = on;
      for (const listener of listeners) listener(on);
    },
  };
}

const SCHEMA = {
  type: 'object',
  properties: {
    corners: { type: 'number', minimum: 0, maximum: 2, multipleOf: 0.05, default: 1 },
    density: {
      type: 'string',
      oneOf: [
        { const: 'compact', title: 'Compact' },
        { const: 'standard', title: 'Standard' },
      ],
      default: 'standard',
    },
  },
};

/** An appearance plugin as the page has it, whose stored settings `setSettings` replaces. */
function customize(): Plugin & { stored: Record<string, unknown> | null } {
  const plugin = {
    id: 'org.jellyfesh.customize',
    stored: null as Record<string, unknown> | null,
    info: { settings_schema: SCHEMA, api_version: '1.6' },
    declares: (capability: string) => capability === 'Appearance',
    get settings() {
      return { corners: 1, density: 'standard', ...(plugin.stored ?? {}) };
    },
    async verify() {},
    async setSettings(values: Record<string, unknown>) {
      plugin.stored = values;
    },
  };
  return plugin as unknown as Plugin & { stored: Record<string, unknown> | null };
}

function setUp(pro = false) {
  const settings = new Settings(new jf.Core(1, 2), jf.LookTrial);
  const proGate = proOf(pro);
  const plugin = customize();
  const trial = new Trial(jf as unknown as Jf, settings, proGate, { plugins: [plugin] }, null);
  return { settings, pro: proGate, plugin, trial };
}

describe('a trial of looks', () => {
  it('shows a tried look on the page and saves nothing until Keep; Undo brings the saved one back', () => {
    const { settings, trial } = setUp();
    const shown: string[] = [];
    settings.onChange((value) => shown.push(value.appearance));
    trial.trySettings((d) => {
      d.appearance = 'dark';
      d.transparency = 0.8;
      // Not a look: a try ignores it.
      d.reduce_effects = true;
    });
    expect(settings.value.appearance).toBe('dark');
    expect(settings.value.reduce_effects).toBe(false);
    expect(settings.savedValue.appearance).toBe('system');
    expect(trial.snapshot).toMatchObject({ active: true, changes: ['Theme', 'Transparency'], needs_pro: false });
    expect(barNote(trial.snapshot)).toBe('keep-or-undo');
    trial.undo();
    expect(settings.value.appearance).toBe('system');
    expect(trial.snapshot).toEqual(NO_TRIAL);
    expect(shown).toEqual(['dark', 'system']);
  });

  it('saves what is not a look at once, beside it, and folds looks into it', () => {
    const { settings, trial } = setUp();
    trial.trySettings((d) => (d.appearance = 'dark'));
    settings.update((d) => {
      d.reduce_effects = true;
      d.lyrics_size = 'large';
    });
    expect(settings.savedValue.reduce_effects).toBe(true);
    expect(settings.savedValue.lyrics_size).toBe('medium');
    expect(trial.snapshot.changes).toEqual(['Theme', 'LyricsSize']);
    trial.leave();
    expect(settings.value.reduce_effects).toBe(true);
    expect(settings.value.appearance).toBe('system');
  });

  it('keeps free looks, and waits for Pro for a Pro look (the Pro sheet opens)', async () => {
    const { settings, trial, pro } = setUp();
    trial.trySettings((d) => (d.panel_material = 'frosted'));
    expect((await trial.keep()).kind).toBe('save');
    expect(settings.savedValue.panel_material).toBe('frosted');

    trial.trySettings((d) => {
      d.glass_style = 'smoked';
      d.style = 'fluid';
    });
    expect(trial.snapshot.needs_pro).toBe(true);
    expect(barNote(trial.snapshot)).toBe('needs-pro');
    expect((await trial.keep()).kind).toBe('needs_pro');
    expect(pro.sheet).toBe(true);
    expect(trial.snapshot.keeping).toBe(true);
    expect(settings.savedValue.glass_style).toBe('standard');
    // A code turns Pro on: the trial is kept.
    pro.set(true);
    await Promise.resolve();
    expect(trial.snapshot.active).toBe(false);
    expect([settings.savedValue.glass_style, settings.savedValue.style]).toEqual(['smoked', 'fluid']);
  });

  it('tries Customize’s settings and keeps them into the plugin (with Pro)', async () => {
    const { settings, trial, plugin, pro } = setUp();
    expect(triesSettings(plugin)).toBe(true);
    await trial.tryPlugin(plugin, { corners: 1.5 });
    expect(trial.snapshot).toMatchObject({ active: true, changes: ['Plugin'], plugin: plugin.id, needs_pro: true });
    expect(shownPluginSettings(trial.snapshot, plugin.id, { corners: 1 })).toEqual({ corners: 1.5, density: 'standard' });
    expect(shownPluginSettings(trial.snapshot, 'org.other', { corners: 1 })).toEqual({ corners: 1 });
    expect(settings.triedPlugin()).toEqual({ id: plugin.id, settings: { corners: 1.5, density: 'standard' } });
    await expect(trial.tryPlugin(plugin, { corners: 'round' })).rejects.toThrow();
    // Back at the stored settings: nothing is tried.
    await trial.tryPlugin(plugin, { corners: 1 });
    expect(trial.snapshot.active).toBe(false);
    await trial.tryPlugin(plugin, { corners: 0.5, density: 'compact' });
    pro.set(true);
    expect((await trial.keep()).kind).toBe('save');
    expect(plugin.stored).toEqual({ corners: 0.5, density: 'compact' });
    expect(trial.snapshot.active).toBe(false);
  });
});
