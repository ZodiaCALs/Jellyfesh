// Motion: the lyrics cascade's order, the curves and durations read from the tokens, and the
// switching tokens (ADR-0045).

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { cascadeStep, MAX_CASCADE_STEPS } from '../../src/lib/drawing/cascade';
import { CASCADE_ROWS, cubicBezier, durationOf, easingOf, picturesReady } from '../../src/lib/motion';

describe('the lyrics cascade', () => {
  it('starts at the line that was active and staggers each line below it', () => {
    // Line 5 became active: lines up to 4 start at once, then one stagger a line.
    expect([2, 3, 4, 5, 6, 7].map((line) => cascadeStep(line, 5))).toEqual([0, 0, 0, 1, 2, 3]);
  });

  it('caps the wait, so far lines start together', () => {
    expect(cascadeStep(40, 5)).toBe(MAX_CASCADE_STEPS);
    expect(cascadeStep(Number.NaN, 5)).toBe(0);
    expect(cascadeStep(3, null)).toBe(0);
  });
});

describe('motion from the tokens', () => {
  it('reads durations, also from the Now Playing motion tokens', () => {
    expect(durationOf('240ms', 0)).toBe(240);
    expect(durationOf('"Deeper 320 ms"', 0)).toBe(320);
    expect(durationOf('"Back 300 ms"', 0)).toBe(300);
    expect(durationOf('0.6s', 0)).toBe(600);
    // As the CSS minifier writes 160ms.
    expect(durationOf('.16s', 0)).toBe(160);
    expect(durationOf('', 160)).toBe(160);
  });

  it('follows cubic-bezier curves', () => {
    const linear = cubicBezier(0, 0, 1, 1);
    for (const t of [0, 0.25, 0.5, 0.75, 1]) expect(linear(t)).toBeCloseTo(t, 5);
    const fluid = easingOf('cubic-bezier(0.22, 1, 0.36, 1)', [0, 0, 1, 1]);
    // Fluid decelerates: well past half-way at the half-way time, monotonic, ends at 1.
    expect(fluid(0.5)).toBeGreaterThan(0.85);
    let last = 0;
    for (let i = 1; i <= 50; i++) {
      const value = fluid(i / 50);
      expect(value).toBeGreaterThanOrEqual(last - 1e-9);
      last = value;
    }
    expect(fluid(1)).toBe(1);
    // Exit accelerates.
    expect(easingOf('cubic-bezier(0.4, 0, 1, 1)', [0, 0, 1, 1])(0.5)).toBeLessThan(0.4);
    // A token that is not a curve falls back.
    expect(easingOf('ease', [0, 0, 1, 1])(0.3)).toBeCloseTo(0.3, 5);
  });
});

describe('switching (ADR-0045)', () => {
  const css = readFileSync(fileURLToPath(new URL('../../generated/tokens.css', import.meta.url)), 'utf8');
  const prop = (name: string) => new RegExp(`${name}:\\s*([^;]+);`).exec(css)?.[1].trim() ?? '';
  const ms = (name: string) => durationOf(prop(name), Number.NaN);

  it('is quicker than the Misty durations it replaces', () => {
    expect(ms('--jf-switching-page-in')).toBeLessThan(ms('--jf-motion-dur-2'));
    expect(ms('--jf-switching-page-back')).toBeLessThan(ms('--jf-motion-dur-1'));
    expect(ms('--jf-switching-popup')).toBeLessThan(ms('--jf-motion-dur-2'));
    expect(ms('--jf-switching-morph')).toBeLessThan(ms('--jf-motion-dur-3'));
    // Misty's Deeper was 320 ms and Back 300 ms; closing is the quicker of the two.
    expect(ms('--jf-switching-now-playing-open')).toBeLessThan(320);
    expect(ms('--jf-switching-now-playing-close')).toBeLessThan(ms('--jf-switching-now-playing-open'));
    expect(prop('--jf-player-open-now-playing')).toBe(`"Deeper ${ms('--jf-switching-now-playing-open')} ms"`);
    expect(prop('--jf-player-close-now-playing')).toBe(`"Back ${ms('--jf-switching-now-playing-close')} ms"`);
  });

  it("settles a list's cascade with the page", () => {
    expect(Number(prop('--jf-switching-cascade-rows'))).toBe(CASCADE_ROWS);
    // The last row that rises starts (rows − 1) steps late and rises over page-in: about 0.3 s, where
    // sixteen rows 24 to 30 ms apart over dur-3 took about 0.8 s.
    const last = (CASCADE_ROWS - 1) * ms('--jf-switching-cascade-step') + ms('--jf-switching-page-in');
    expect(last).toBeLessThanOrEqual(320);
  });
});

describe('a cover growing into its page', () => {
  it("waits for the page's pictures only while they are coming", async () => {
    // No picture yet (a cover is asked for once it nears the screen, which cannot happen while
    // the transition holds the frames): the transition goes on at once (ADR-0045).
    let looks = 0;
    const empty = { querySelectorAll: () => (looks++, []) } as unknown as Element;
    await picturesReady(empty, 10_000);
    expect(looks).toBe(1);
    // A picture loading: until it has loaded.
    let polls = 0;
    const loading = { querySelectorAll: () => [{ complete: ++polls > 2 }] } as unknown as Element;
    await picturesReady(loading, 10_000);
    expect(polls).toBe(3);
  });
});
