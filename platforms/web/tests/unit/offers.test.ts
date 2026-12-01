// "What {Service} Gives Jellyfesh" (docs/ui.md; ADR-0029 §4): the core's offers through the wasm
// build of jf-web (`npm run wasm`), in the spec's words and order.

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import * as jf from '../../generated/wasm/jf_web.js';
import { offerLine } from '../../src/lib/offers';

beforeAll(() => {
  const wasm = fileURLToPath(new URL('../../generated/wasm/jf_web_bg.wasm', import.meta.url));
  jf.initSync({ module: readFileSync(wasm) });
});

function lines(capabilities: string[], qualities: string[], remote: boolean, unsupported: string[], service = 'Example Music'): string[] {
  const answer = JSON.parse(jf.source_offers(JSON.stringify(capabilities), JSON.stringify(qualities), remote, JSON.stringify(unsupported)));
  return answer.offers.map((offer: never) => offerLine(offer, service, answer.best));
}

describe('what a source gives Jellyfesh', () => {
  it('lists what the manifest gives, less the lists the source does not keep, in the core’s order', () => {
    expect(lines(['Auth', 'Search', 'Library', 'Lyrics', 'Download', 'Comments'], ['Lossless', 'Master', 'High'], false, ['liked_artists'])).toEqual([
      'Songs, albums, artists and playlists in Search',
      'Your liked songs',
      'Your liked albums',
      'Your playlists',
      'Lyrics',
      'Comments',
      'Downloads',
      'Streaming up to Master',
    ]);
  });

  it('names the service for remote playback, and lists nothing for nothing', () => {
    expect(lines(['Search', 'Remote'], [], true, [], 'Spotify')).toEqual([
      'Songs, albums, artists and playlists in Search',
      'Plays on Spotify’s own apps and devices',
    ]);
    expect(lines([], [], false, [])).toEqual([]);
  });

  it('knows a newer community plugin by this release’s version', () => {
    expect(jf.community_update('community.unofficial.qqmusic', '0.0.1')).toMatch(/^\d+\.\d+\.\d+/);
    expect(jf.community_update('community.unofficial.qqmusic', '999.0.0')).toBeUndefined();
    expect(jf.plain_audio(new TextEncoder().encode('fLaC'))).toBe(true);
    expect(jf.plain_audio(new Uint8Array([1, 2, 3, 4, 5, 6, 7, 8]))).toBe(false);
    expect(jf.is_preview(240_000, 30_000)).toBe(true);
  });
});
