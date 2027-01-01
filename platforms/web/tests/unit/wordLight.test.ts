// How the words of a line light (src/lib/drawing/wordLight.ts; ADR-0059): what the settings and how much moves
// come to, when the letters of a long note swell, and where the font sets them.

import { describe, expect, it } from 'vitest';
import { letterSpots, swells, wordLight } from '../../src/lib/drawing/wordLight';

const ALL = { word_by_word: true, word_rise: true, word_grow: true };

describe('how words light', () => {
  it('fill, rise and swell where the page is lively, and only fill where it is calm', () => {
    expect(wordLight(ALL, 'lively')).toEqual({ light: 'fill', rises: true, grows: true });
    expect(wordLight({ ...ALL, word_rise: false }, 'lively')).toEqual({ light: 'fill', rises: false, grows: true });
    expect(wordLight({ ...ALL, word_grow: false }, 'lively')).toEqual({ light: 'fill', rises: true, grows: false });
    expect(wordLight(ALL, 'calm')).toEqual({ light: 'fill', rises: false, grows: false });
  });

  it('light with their line where less movement is asked for, and each at once with Animations off', () => {
    expect(wordLight(ALL, 'fades')).toEqual({ light: 'line', rises: false, grows: false });
    expect(wordLight(ALL, 'none')).toEqual({ light: 'word', rises: false, grows: false });
  });

  it('light with their line with Word by Word off, whatever moves', () => {
    for (const movement of ['lively', 'calm', 'fades', 'none'] as const) {
      expect(wordLight({ ...ALL, word_by_word: false }, movement)).toEqual({ light: 'line', rises: false, grows: false });
    }
  });
});

describe('a long note', () => {
  it('goes through its letters from the first to the last, and ends with the word', () => {
    const { at, each } = swells(5, 1600, 0.5);
    expect(each).toBe(800);
    expect(at).toEqual([0, 200, 400, 600, 800]);
    expect(at.at(-1)! + each).toBe(1600);
  });

  it('of one letter takes all of it', () => {
    expect(swells(1, 1200, 0.5)).toEqual({ at: [0], each: 1200 });
  });
});

describe('the letters of a word', () => {
  it('follow one another with the room between them', () => {
    // Without a canvas to measure with, every letter takes the same room.
    const spots = letterSpots(['l', 'o', 'v', 'e'], '700 sans-serif', -0.02);
    expect(spots.map(({ text }) => text).join('')).toBe('love');
    expect(spots.map(({ x }) => Number(x.toFixed(2)))).toEqual([0, 0.98, 1.96, 2.94]);
    expect(spots.every(({ kern }) => kern === 0)).toBe(true);
    expect(letterSpots(['l', 'o', 'v', 'e'], '700 sans-serif', -0.02)).toBe(spots);
  });
});
