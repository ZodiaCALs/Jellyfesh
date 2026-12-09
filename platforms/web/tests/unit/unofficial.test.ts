// Allow Unofficial Plugins in Jellyfesh Web (ADR-0033; docs/ui.md, "Settings › Sources"): the page
// keeps the switch and its accepted warning, and hands every change to jf-web's community_switch,
// the core's rule (the wasm build, `npm run wasm`).

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import * as jf from '../../generated/wasm/jf_web.js';
import type { Jf } from '../../src/lib/core/wasm';
import { Plugin, PluginHost } from '../../src/lib/plugins/host';
import type { Store } from '../../src/lib/plugins/storage';

beforeAll(() => {
  const wasm = fileURLToPath(new URL('../../generated/wasm/jf_web_bg.wasm', import.meta.url));
  jf.initSync({ module: readFileSync(wasm) });
});

/** The settings a page keeps (only what the switch reads and writes). */
class FakeStore {
  globals = new Map<string, unknown>();
  async getGlobal<T>(name: string): Promise<T | null> {
    return (this.globals.get(name) as T | undefined) ?? null;
  }
  async setGlobal<T>(name: string, value: T): Promise<void> {
    this.globals.set(name, structuredClone(value));
  }
  async installed() {
    return [];
  }
}

/** A plugin as the switch sees it: official or not, on or off by its own switch. */
function plugin(id: string, official: boolean, enabled = false) {
  return {
    id,
    official,
    state: { enabled },
    async setEnabled(on: boolean) {
      this.state.enabled = on;
    },
  };
}

async function host(store: FakeStore): Promise<PluginHost> {
  const host = new PluginHost(jf as unknown as Jf, store as unknown as Store);
  // No plugins/index.json outside a page: nothing is bundled here; the test hands its plugins over.
  await host.load();
  return host;
}

describe('Allow Unofficial Plugins', () => {
  it('stays off until its one warning is accepted, then turns every unofficial plugin on', async () => {
    const store = new FakeStore();
    const page = await host(store);
    expect(page.allowCommunity).toBe(false);
    expect(page.communityWarning).toBe(true);
    const netease = plugin('community.unofficial.netease', false);
    const qq = plugin('community.unofficial.qqmusic', false);
    const subsonic = plugin('org.jellyfesh.subsonic', true);
    page.plugins = [netease, qq, subsonic] as never;

    // On before the warning: refused, nothing turns on.
    expect(await page.setCommunitySwitch('on')).toBe(false);
    expect(netease.state.enabled).toBe(false);

    // The warning accepted: on, every unofficial plugin with it; official ones keep their own switch.
    expect(await page.setCommunitySwitch('accept')).toBe(true);
    expect([netease.state.enabled, qq.state.enabled, subsonic.state.enabled]).toEqual([true, true, false]);
    expect(page.communityWarning).toBe(false);
    expect(store.globals.get('communitySwitch')).toEqual({ on: true, warning_accepted: true });

    // Off: they all stop (the switch blocks them), and the warning stays accepted.
    qq.state.enabled = false; // turned off by hand meanwhile
    expect(await page.setCommunitySwitch('off')).toBe(false);
    expect(page.communityWarning).toBe(false);
    expect(store.globals.get('communitySwitch')).toEqual({ on: false, warning_accepted: true });

    // On again with no second warning: every unofficial plugin is on, the one turned off by hand too.
    expect(await page.setCommunitySwitch('on')).toBe(true);
    expect(qq.state.enabled).toBe(true);
  });

  it('starts an unofficial plugin nobody changed on only while the switch is on', async () => {
    const off = await host(new FakeStore());
    const entry = { id: 'community.unofficial.netease', official: false, installed: null };
    const empty = { state: null, kv: [], secrets: [] };
    expect(new Plugin(entry as never, off, empty).state.enabled).toBe(false);

    const kept = new FakeStore();
    kept.globals.set('communitySwitch', { on: true, warning_accepted: true });
    const on = await host(kept);
    expect(new Plugin(entry as never, on, empty).state.enabled).toBe(true);
    // Official plugins start on either way.
    expect(new Plugin({ ...entry, id: 'org.jellyfesh.subsonic', official: true } as never, off, empty).state.enabled).toBe(true);
  });

  it('is kept between visits, and an earlier version’s switch waits for the warning', async () => {
    const earlier = new FakeStore();
    earlier.globals.set('allowCommunity', true); // Allow Community Plugins, before ADR-0033
    const page = await host(earlier);
    expect(page.allowCommunity).toBe(false);
    expect(page.communityWarning).toBe(true);
    expect(earlier.globals.get('communitySwitch')).toEqual({ on: false, warning_accepted: false });

    const kept = new FakeStore();
    kept.globals.set('communitySwitch', { on: true, warning_accepted: true });
    const again = await host(kept);
    expect(again.allowCommunity).toBe(true);
    expect(again.communityWarning).toBe(false);
  });
});
