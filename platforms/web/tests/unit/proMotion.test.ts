// How the owner's control panel moves (website/admin/motion.js, ADR-0056): its springs are the contract's
// (tests/contract/movement.json), its values the design tokens' group `movement`, and its curves are what
// CSS takes. What moves on the pages is tested in a browser (tests/e2e/admin-motion.spec.ts).

import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { MOVE, curve, springAt } from '../../../../website/admin/motion.js';

const read = (path: string) => JSON.parse(readFileSync(fileURLToPath(new URL(`../../../../${path}`, import.meta.url)), 'utf8'));
const contract = read('tests/contract/movement.json');
const tokens = read('design/tokens.json');

describe('movement', () => {
  it('is on the springs of the contract', () => {
    for (const { name, response_ms, bounce, settles_ms, at } of contract.springs) {
      const spring = name === 'standard' ? MOVE.standard : MOVE.snappy;
      expect(spring).toEqual({ response: response_ms, bounce, settles: settles_ms });
      for (const [ms, where] of at) expect(Math.abs(springAt(spring, ms) - where), `${name} at ${ms} ms`).toBeLessThanOrEqual(0.002);
    }
  });

  it('gives CSS the same spring, from 0 to 1 in even steps', () => {
    for (const spring of [MOVE.standard, MOVE.snappy]) {
      const points = /^linear\((.+)\)$/.exec(curve(spring))![1].split(', ').map(Number);
      expect(points[0]).toBe(0);
      expect(points.at(-1)).toBe(1);
      // Most of the way is done in 200 ms, all of it in 500.
      expect(spring.settles).toBeLessThanOrEqual(500);
      expect(springAt(spring, 200)).toBeGreaterThan(0.9);
      points.forEach((where, i) => expect(Math.abs(where - (i === points.length - 1 ? 1 : springAt(spring, (spring.settles * i) / (points.length - 1))))).toBeLessThan(0.001));
    }
  });

  it('has the values of the Lively column', () => {
    const value = (name: string, group = 'movement') => {
      const found = tokens[group][name].$value;
      return typeof found === 'object' ? found.value : found;
    };
    expect(MOVE).toMatchObject({
      standard: { response: value('response'), bounce: value('bounce') },
      snappy: { response: value('snappy-response'), bounce: value('snappy-bounce') },
      fade: value('fade'),
      fadeOut: value('fade-out'),
      run: value('dur-2', 'motion'),
      pageRise: value('page-rise'),
      sectionShift: value('section-shift'),
      cascadeStep: value('cascade-step'),
      cascadeRows: value('cascade-rows'),
      cascadeRise: value('cascade-rise'),
      cascadeScale: value('cascade-scale'),
      popScale: value('pop-scale'),
      sheetScale: value('sheet-scale'),
      sheetRise: value('sheet-rise'),
      noticeShift: value('notice-shift'),
    });
    // With less movement a fade is at most dur-1.
    expect(MOVE.less).toBeLessThanOrEqual(value('dur-1', 'motion'));
    const css = readFileSync(fileURLToPath(new URL('../../../../website/admin/admin.css', import.meta.url)), 'utf8');
    expect(css).toMatch(new RegExp(`\\.btn:active:not\\(:disabled\\) \\{\\s+transform: scale\\(${value('press-scale')}\\)`));
    expect(css).toContain(`translate: 0 -${value('hover-lift')}px`);
  });
});
