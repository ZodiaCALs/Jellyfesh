// The sources' likes and playlists on the page: the age line of a kept list, the API 1.3 answers as
// the plugin host reads them from a component, and lists that come after another account became active.

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it, vi } from 'vitest';
import * as jf from '../../generated/wasm/jf_web.js';
import type { Jf } from '../../src/lib/core/wasm';
import { updatedText } from '../../src/lib/i18n/index.svelte';
import { downloadFromJco, playlistPageFromJco } from '../../src/lib/plugins/convert';
import type { Plugin } from '../../src/lib/plugins/host';
import { SourceLibraries } from '../../src/lib/state/sourceLibrary.svelte';

beforeAll(() => {
  const wasm = fileURLToPath(new URL('../../generated/wasm/jf_web_bg.wasm', import.meta.url));
  jf.initSync({ module: readFileSync(wasm) });
});

describe('another account becomes active while lists load', () => {
  const page = (title: string) => playlistPageFromJco({ entries: [{ item: { id: title, kind: 'playlist', title, explicit: false, playable: true }, owned: true, songsListed: true }] });

  /** Long enough for an answer to reach the lists. */
  const settled = () => new Promise((done) => setTimeout(done, 20));

  /** A source with the accounts a and b, whose playlists come, or fail, when the test says so. */
  function source() {
    const asked: { account: string; come: (title: string) => void; fail: (error: Error) => void }[] = [];
    const plugin = {
      id: 'org.example.music',
      name: 'Example Music',
      info: { content_policy: { attribution: null } },
      state: { accounts: { active: 'a' } },
      networkError: null,
      likes: () => new Promise(() => {}),
      playlists: () =>
        new Promise((resolve, reject) => {
          asked.push({ account: plugin.state.accounts.active, come: (title) => resolve(page(title)), fail: reject });
        }),
    };
    const lists = new SourceLibraries(
      jf as unknown as Jf,
      { usable: () => [plugin], get: () => plugin } as never,
      { sourceLibraries: async () => null, saveSourceLibraries: async () => {} } as never,
    );
    lists.cover();
    const playlists = () => lists.playlists[0]?.lists.map((list) => [list.entries.map((entry) => entry.item.title), list.loading, list.error])[0];
    const use = (account: string) => {
      const from = plugin.state.accounts.active;
      plugin.state.accounts.active = account;
      lists.accountChanged(plugin as unknown as Plugin, from, account, []);
    };
    return { lists, asked, playlists, use };
  }

  it('an answer for the account before is not shown as this one’s', async () => {
    const { lists, asked, playlists, use } = source();
    lists.shown('playlists');
    use('b');
    expect(asked.map((call) => call.account)).toEqual(['a', 'b']);
    asked[0].come('A’s');
    await settled();
    expect(playlists()).toEqual([[], true, null]);
    asked[1].come('B’s');
    await vi.waitFor(() => expect(playlists()).toEqual([['B’s'], false, null]));
  });

  it('nor is its failure, when its plugin was stopped for the switch', async () => {
    const { lists, asked, playlists, use } = source();
    lists.shown('playlists');
    use('b');
    asked[1].come('B’s');
    await vi.waitFor(() => expect(playlists()).toEqual([['B’s'], false, null]));
    asked[0].fail(new Error('The plugin was restarted.'));
    await settled();
    expect(playlists()).toEqual([['B’s'], false, null]);
  });
});

describe('the age of a kept list', () => {
  const at = Date.UTC(2026, 10, 24, 12, 0, 0);
  it('says just now within a minute, then minutes, hours and days', () => {
    expect(updatedText(at, at + 20_000)).toBe('Updated just now');
    expect(updatedText(at, at - 5_000)).toBe('Updated just now');
    expect(updatedText(at, at + 5 * 60_000 + 30_000)).toBe('Updated 5 minutes ago');
    expect(updatedText(at, at + 61_000)).toBe('Updated 1 minute ago');
    expect(updatedText(at, at + 3 * 3_600_000)).toBe('Updated 3 hours ago');
    expect(updatedText(at, at + 2 * 86_400_000 + 5_000)).toBe('Updated 2 days ago');
  });
});

describe('API 1.3 answers', () => {
  const item = { id: 'p1', kind: 'playlist', title: 'Road Trip', explicit: false, playable: true };
  it('reads a page of playlists', () => {
    const page = playlistPageFromJco({ entries: [{ item, owned: false, songsListed: false }], next: 'c2', total: 7 });
    expect(page.next).toBe('c2');
    expect(page.total).toBe(7);
    expect(page.entries[0].item.kind).toBe('Playlist');
    expect(page.entries[0].item.title).toBe('Road Trip');
    expect(page.entries[0].owned).toBe(false);
    expect(page.entries[0].songs_listed).toBe(false);
    expect(playlistPageFromJco({ entries: [] }).next).toBeNull();
  });

  it('reads where to download a file', () => {
    const info = downloadFromJco({
      url: 'https://music.example/rest/download?id=1',
      headers: [{ name: 'X-Token', value: 't' }],
      container: 'flac',
      size: 12345678n,
      original: true,
      fileName: undefined,
    });
    expect(info).toEqual({
      url: 'https://music.example/rest/download?id=1',
      headers: [{ name: 'X-Token', value: 't' }],
      container: 'flac',
      size: 12345678,
      original: true,
      file_name: null,
    });
  });
});
