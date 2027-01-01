// The lyrics' weight and colour move from Customize's settings into the page's own, once (ADR-0059 §2).

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import * as jf from '../../generated/wasm/jf_web.js';
import { carryLyricsOver } from '../../src/lib/carryOver';
import { Settings } from '../../src/lib/state/settings.svelte';

beforeAll(() => {
  const wasm = fileURLToPath(new URL('../../generated/wasm/jf_web_bg.wasm', import.meta.url));
  jf.initSync({ module: readFileSync(wasm) });
});

function browser() {
  const kept = new Map<string, unknown>();
  const store = {
    getGlobal: async <T>(name: string) => (kept.get(name) as T) ?? null,
    setGlobal: async <T>(name: string, value: T) => void kept.set(name, value),
  };
  const settings = new Settings(new jf.Core(1, 2), jf.LookTrial);
  const start = (stored: Record<string, unknown> | null) =>
    carryLyricsOver(jf, store, settings, (plugin) => (plugin === 'org.jellyfesh.customize' ? stored : null));
  return { settings, start };
}

describe('what Customize had of the lyrics', () => {
  it('becomes the page’s at the first start, and is not looked for again', async () => {
    const { settings, start } = browser();
    await start({ corners: 1.5, lyrics_weight: 'heavy', highlight: 'custom', highlight_colour: '#00A0FF' });
    expect(settings.savedValue.lyrics_weight).toBe('heavy');
    expect(settings.savedValue.lyrics_colour).toEqual({ kind: 'custom', rgb: 0x00a0ff });
    settings.update((draft) => (draft.lyrics_weight = null));
    await start({ lyrics_weight: 'heavy' });
    expect(settings.savedValue.lyrics_weight).toBeNull();
  });

  it('leaves what the person chose in the page, and nothing where they had chosen nothing', async () => {
    const chosen = browser();
    chosen.settings.update((draft) => (draft.lyrics_weight = 'medium'));
    await chosen.start({ lyrics_weight: 'heavy', highlight: 'accent' });
    expect(chosen.settings.value.lyrics_weight).toBe('medium');
    expect(chosen.settings.value.lyrics_colour).toEqual({ kind: 'accent' });

    const plain = browser();
    await plain.start({ lyrics_weight: 'bold', highlight: 'artwork' });
    expect([plain.settings.value.lyrics_weight, plain.settings.value.lyrics_colour]).toEqual([null, null]);
    const none = browser();
    await none.start(null);
    expect(none.settings.value.lyrics_weight).toBeNull();
  });
});
