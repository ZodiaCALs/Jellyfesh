// A plugin's worker stopped while it starts (src/lib/plugins/host.ts): another account became active, so
// the next call wants a fresh one. The start ends at once, and what waits in the queue goes on.

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import * as jf from '../../generated/wasm/jf_web.js';
import type { Jf } from '../../src/lib/core/wasm';
import { Plugin } from '../../src/lib/plugins/host';

beforeAll(() => {
  const wasm = fileURLToPath(new URL('../../generated/wasm/jf_web_bg.wasm', import.meta.url));
  jf.initSync({ module: readFileSync(wasm) });
});

/** Every worker made, in order: they say nothing by themselves, as one that is still starting. */
let workers: { terminated: boolean; onmessage: ((event: { data: unknown }) => void) | null; onerror: ((event: { message: string }) => void) | null }[];

beforeEach(() => {
  workers = [];
  vi.stubGlobal(
    'Worker',
    class {
      terminated = false;
      onmessage = null;
      onerror = null;
      constructor() {
        workers.push(this);
      }
      postMessage() {}
      terminate() {
        this.terminated = true;
      }
    },
  );
});

afterEach(() => {
  vi.unstubAllGlobals();
});

function plugin() {
  const id = 'org.example.music';
  const host = { jf: jf as unknown as Jf, allowCommunity: true, proActive: true, known: () => true, changed: () => {}, remember: () => {}, store: { saveState: async () => {} } };
  const installed = { package: new Uint8Array(), module: new Uint8Array(), cores: [] };
  return new Plugin({ id, official: true, installed, wasm_sha256: '' } as never, host as never, { state: null, kv: [], secrets: [] });
}

describe('a worker stopped while it starts', () => {
  it('ends the start at once, and the next one makes a new worker', async () => {
    const music = plugin();
    const start = music.start();
    expect(workers).toHaveLength(1);
    music.stop();
    await expect(start).rejects.toThrow('The plugin was restarted.');
    expect(workers[0].terminated).toBe(true);
    const again = music.start();
    await vi.waitFor(() => expect(workers).toHaveLength(2));
    expect(workers[1].terminated).toBe(false);
    music.stop();
    await expect(again).rejects.toThrow('The plugin was restarted.');
  });

  it('says why the package does not load, not that it was restarted', async () => {
    const music = plugin();
    const start = music.start();
    workers[0].onmessage!({ data: { type: 'fatal', message: 'the package is damaged' } });
    await expect(start).rejects.toThrow('the package is damaged');
    expect(workers[0].terminated).toBe(true);
  });

  it('lets the calls behind it go on with a fresh one', async () => {
    const music = plugin();
    const first = music.call('library.playlists', []);
    const second = music.call('library.playlists', []);
    const failed = expect(first).rejects.toThrow('The plugin was restarted.');
    await vi.waitFor(() => expect(workers).toHaveLength(1));
    music.stop();
    await failed;
    await vi.waitFor(() => expect(workers).toHaveLength(2));
    const over = expect(second).rejects.toThrow('The plugin was restarted.');
    music.stop();
    await over;
  });
});
