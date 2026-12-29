// Where a track of choices scrolls to (src/lib/tracks.ts): the chosen one to its middle, never past
// its ends.

import { describe, expect, it } from 'vitest';
import { middleOf } from '../../src/lib/tracks';

describe('middleOf', () => {
  const track = { clientWidth: 200, scrollWidth: 500 };

  it('brings an option to the middle of its track', () => {
    expect(middleOf(track, 220, 60)).toBe(150);
  });

  it('stops at the ends', () => {
    expect(middleOf(track, 3, 60)).toBe(0);
    expect(middleOf(track, 437, 60)).toBe(300);
  });

  it('leaves a track alone that shows all its options', () => {
    expect(middleOf({ clientWidth: 300, scrollWidth: 300 }, 240, 60)).toBe(0);
  });

  it('starts an option wider than the track in its middle too', () => {
    expect(middleOf(track, 100, 260)).toBe(130);
  });
});
