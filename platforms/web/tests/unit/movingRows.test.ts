// The lists that move (src/lib/rows.ts) and the marks that glide (src/lib/tracks.ts): what stays itself when a
// list changes, when it only goes on, and how a mark is drawn on its way.

import { describe, expect, it } from 'vitest';
import { firstThat, goesOn, keysOf } from '../../src/lib/rows';
import { asDrawn, between } from '../../src/lib/tracks';

describe('the keys of a list', () => {
  it('stay with what they name, wherever it stands', () => {
    expect(keysOf(['a', 'b', 'c'])).toEqual(['a', 'b', 'c']);
    expect(keysOf(['c', 'a', 'b'])).toEqual(['c', 'a', 'b']);
  });

  it('tell two of the same apart', () => {
    const keys = keysOf(['a', 'b', 'a', 'a']);
    expect(new Set(keys).size).toBe(4);
    expect(keys[0]).toBe('a');
  });
});

describe('whether a list only goes on', () => {
  it('does with its next page, and with nothing new', () => {
    expect(goesOn(['a', 'b'], ['a', 'b', 'c'])).toBe(true);
    expect(goesOn(['a', 'b'], ['a', 'b'])).toBe(true);
    expect(goesOn([], ['a'])).toBe(true);
  });

  it('does not when something moved, came between or went', () => {
    expect(goesOn(['a', 'b'], ['b', 'a'])).toBe(false);
    expect(goesOn(['a', 'b'], ['a', 'x', 'b'])).toBe(false);
    expect(goesOn(['a', 'b'], ['a'])).toBe(false);
  });
});

describe('the first row in view', () => {
  it('is found without looking at all of them', () => {
    let looks = 0;
    const reaches = (from: number) => (index: number) => {
      looks += 1;
      return index >= from;
    };
    expect(firstThat(5000, reaches(3210))).toBe(3210);
    expect(looks).toBeLessThan(15);
    expect(firstThat(5000, reaches(0))).toBe(0);
    expect(firstThat(5000, () => false)).toBe(5000);
    expect(firstThat(0, () => true)).toBe(0);
  });
});

describe('a mark on its way', () => {
  const from = { x: 10, y: 4, width: 80, height: 30 };
  const to = { x: 110, y: 4, width: 40, height: 30 };

  it('is drawn where it was, in the place it has now', () => {
    expect(asDrawn(from, to)).toBe('translate(-100px, 0px) scale(2, 1)');
    expect(asDrawn(to, to)).toBe('translate(0px, 0px) scale(1, 1)');
  });

  it('turns round from between, also past its end', () => {
    expect(between(from, to, 0.5)).toEqual({ x: 60, y: 4, width: 60, height: 30 });
    expect(between(from, to, 1.1).x).toBeCloseTo(120, 9);
  });
});
