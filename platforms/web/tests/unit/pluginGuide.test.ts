// The plugin guide's pages (ADR-0048): their order, turning them, the plugins its fourth lists, and the
// strong words in its sentences.

import { describe, expect, it } from 'vitest';
import { emphasised, GUIDE_PAGES, guidePlugins, guideTitle, turned } from '../../src/lib/pluginGuide';

describe('the plugin guide', () => {
  it('has five pages, each with its title', () => {
    expect(GUIDE_PAGES.map(guideTitle)).toEqual([
      'What Plugins Are',
      'Add a Source',
      'Unofficial Plugins',
      'Turn On, Update and Uninstall',
      'Install from a File',
    ]);
  });

  it('turns a page at a time and stops at either end', () => {
    expect(turned(0, 1)).toBe(1);
    expect(turned(3, -1)).toBe(2);
    expect(turned(0, -1)).toBe(0);
    expect(turned(4, 1)).toBe(4);
  });

  it('lists the installed plugins, sources first, each kind in the order it came', () => {
    const plugin = (id: string, extension: boolean) => ({ id, extension });
    const installed = [plugin('ai-lyrics', true), plugin('jellyfin', false), plugin('customize', true), plugin('subsonic', false)];
    expect(guidePlugins(installed).map(({ id }) => id)).toEqual(['jellyfin', 'subsonic', 'ai-lyrics', 'customize']);
    expect(guidePlugins([])).toEqual([]);
  });

  it('makes the words between two pairs of asterisks strong, wherever a language has them', () => {
    expect(emphasised('**Sources** play music.')).toEqual([
      { text: 'Sources', strong: true },
      { text: ' play music.', strong: false },
    ]);
    expect(emphasised('音楽を再生する**ソース**。')).toEqual([
      { text: '音楽を再生する', strong: false },
      { text: 'ソース', strong: true },
      { text: '。', strong: false },
    ]);
    expect(emphasised('No strong words')).toEqual([{ text: 'No strong words', strong: false }]);
  });
});
