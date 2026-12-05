// AI Sorting in Jellyfesh Web (ADR-0030 §10): the plugin's answers as the host reads them from a
// component (API 1.4, `sorter`).

import { describe, expect, it } from 'vitest';
import { facetToJco, sorterPlanFromJco, sortSongToJco, verdictsFromJco } from '../../src/lib/plugins/convert';

describe('the sorter’s answers', () => {
  it('reads a plan, Mood unavailable without a text model', () => {
    const plan = sorterPlanFromJco({
      engine: 'AI Sorting',
      facets: [
        { facet: 'language', need: { tag: 'nothing' } },
        { facet: 'style', need: { tag: 'nothing' } },
        { facet: 'mood', need: { tag: 'unavailable', val: 'there is no text model on this device' } },
      ],
      lyrics: true,
    });
    expect(plan).toEqual({
      engine: 'AI Sorting',
      facets: [
        { facet: 'Language', need: 'Nothing' },
        { facet: 'Style', need: 'Nothing' },
        { facet: 'Mood', need: { Unavailable: 'there is no text model on this device' } },
      ],
      lyrics: true,
    });
    expect(sorterPlanFromJco({ engine: 'x', facets: [{ facet: 'mood', need: { tag: 'model', val: 'granite' } }], lyrics: false }).facets[0].need).toEqual({
      Model: 'granite',
    });
  });

  it('sends songs as text, without the fields a song lacks', () => {
    expect(facetToJco('Language')).toBe('language');
    expect(facetToJco('Mood')).toBe('mood');
    expect(
      sortSongToJco({ key: 3, title: '月亮代表我的心', artist: '邓丽君', album: null, genres: ['C-Pop'], language: 'zh', lyrics: null }),
    ).toEqual({ key: 3, title: '月亮代表我的心', artist: '邓丽君', album: undefined, genres: ['C-Pop'], language: 'zh', lyrics: undefined });
  });

  it('reads verdicts', () => {
    expect(verdictsFromJco([{ key: 0, group: 'ja', basis: 'lyrics', confidence: 0.9 }])).toEqual([
      { key: 0, group: 'ja', basis: 'Lyrics', confidence: 0.9 },
    ]);
  });
});
