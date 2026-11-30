// Master and Hi-Res (ADR-0029 §2; docs/ui.md, "The quality menu"): how a source is asked for a level
// (the core's stream_request, the wasm build of jf-web: `npm run wasm`), the levels Settings ›
// Playback › Streaming lists, and their words.

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import * as jf from '../../generated/wasm/jf_web.js';
import type { Quality, StreamingQuality } from '../../src/lib/core/types';
import { levelName, streamingLevels } from '../../src/lib/details';

beforeAll(() => {
  const wasm = fileURLToPath(new URL('../../generated/wasm/jf_web_bg.wasm', import.meta.url));
  jf.initSync({ module: readFileSync(wasm) });
});

function ask(apiVersion: string, offered: Quality[], level: Quality): { streaming: boolean; quality: Quality } {
  return JSON.parse(jf.stream_request(apiVersion, JSON.stringify(offered), JSON.stringify(level)));
}

const SUBSONIC: Quality[] = ['Lossless', 'High', 'Normal', 'Low'];
const QQ_MUSIC: Quality[] = ['Master', 'HiRes', 'Lossless', 'High', 'Normal', 'Low'];

describe('how a source is asked for a level', () => {
  it('asks a 1.3 plugin through playback, never above Lossless', () => {
    for (const level of ['Master', 'HiRes', 'Lossless'] as Quality[]) {
      expect(ask('1.3', SUBSONIC, level)).toEqual({ streaming: false, quality: 'Lossless' });
    }
    expect(ask('1.3', SUBSONIC, 'Normal')).toEqual({ streaming: false, quality: 'Normal' });
  });

  it('asks a 1.4 plugin that lists Hi-Res or Master through streaming, at the levels it lists', () => {
    for (const level of QQ_MUSIC) expect(ask('1.4', QQ_MUSIC, level)).toEqual({ streaming: true, quality: level });
    expect(ask('1.4', ['HiRes', 'Lossless', 'High'], 'Master')).toEqual({ streaming: true, quality: 'HiRes' });
  });

  it('keeps playback for a 1.4 plugin without the new levels', () => {
    expect(ask('1.4', SUBSONIC, 'Master')).toEqual({ streaming: false, quality: 'Lossless' });
  });

  it('reads the setting’s new values', () => {
    expect(JSON.parse(jf.streaming_level('master', false))).toBe('Master');
    expect(JSON.parse(jf.streaming_level('hi_res', true))).toBe('HiRes');
    expect(JSON.parse(jf.streaming_level('auto', false))).toBe('Lossless');
  });
});

describe('Settings › Playback › Streaming', () => {
  it('lists Master and Hi-Res only where a source offers them', () => {
    expect(streamingLevels([SUBSONIC], 'auto')).toEqual(['auto', 'lossless', 'high', 'normal', 'low']);
    expect(streamingLevels([SUBSONIC, QQ_MUSIC], 'auto')).toEqual(['auto', 'master', 'hi_res', 'lossless', 'high', 'normal', 'low']);
    expect(streamingLevels([['HiRes', 'Lossless']], 'auto')).toEqual(['auto', 'hi_res', 'lossless', 'high', 'normal', 'low']);
    expect(streamingLevels([], 'auto')).toEqual(['auto', 'lossless', 'high', 'normal', 'low']);
  });

  it('keeps the chosen level listed when no source offers it any more', () => {
    expect(streamingLevels([SUBSONIC], 'master')).toEqual(['auto', 'master', 'lossless', 'high', 'normal', 'low']);
    expect(streamingLevels([], 'hi_res')).toEqual(['auto', 'hi_res', 'lossless', 'high', 'normal', 'low']);
  });

  it('words every level', () => {
    const levels: StreamingQuality[] = ['auto', 'master', 'hi_res', 'lossless', 'high', 'normal', 'low'];
    expect(levels.map(levelName)).toEqual(['Auto', 'Master', 'Hi-Res', 'Lossless', 'High', 'Normal', 'Low']);
  });
});
