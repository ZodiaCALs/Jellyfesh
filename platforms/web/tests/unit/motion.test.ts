// How the page moves (src/lib/motion.ts; ADR-0056): the level every setting comes to and the two springs,
// against tests/contract/movement.json; what each row of the table in docs/ui.md, "Movement", is for a level;
// and the keyframes and styles made of it. Also the lyrics' cascade.

import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import type { Animations } from '../../src/lib/core/types';
import { cascadeStep, MAX_CASCADE_STEPS } from '../../src/lib/drawing/cascade';
import {
  cubicBezier,
  drawnAt,
  facing,
  framesOf,
  letsGo,
  type Move,
  type Movement,
  movementCss,
  movementOf,
  type Pace,
  type Plan,
  planFor,
  plan,
  setMovement,
  SNAPPY,
  type Spring,
  springPace,
  STANDARD,
} from '../../src/lib/motion';
import { amount, bezier, token } from '../../src/lib/tokens';

interface Contract {
  allowed: { animations: Animations; movement: Movement; reduce_effects: boolean; system_less: boolean; system_none: boolean }[];
  springs: {
    name: string;
    response_ms: number;
    bounce: number;
    damping_ratio: number;
    stiffness: number;
    settles_ms: number;
    at: [number, number][];
  }[];
}
const contract = JSON.parse(readFileSync(new URL('../../../../tests/contract/movement.json', import.meta.url), 'utf8')) as Contract;

const LEVELS: Movement[] = ['lively', 'calm', 'fades', 'none'];
const planOf = (movement: Movement) => planFor(movement, true);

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

describe('how much moves', () => {
  it('is what the contract says for every setting and wish', () => {
    expect(contract.allowed.length).toBe(24);
    for (const row of contract.allowed) {
      expect(movementOf(row.animations, row.system_less, row.system_none, row.reduce_effects), JSON.stringify(row)).toBe(row.movement);
    }
  });

  it('is in force for what starts from then on', () => {
    setMovement('calm');
    expect(plan().movement).toBe('calm');
    setMovement('lively');
    expect(plan().movement).toBe('lively');
  });
});

describe('the springs', () => {
  const ours: Record<string, Spring> = { standard: STANDARD, snappy: SNAPPY };

  it("are the contract's, from the tokens", () => {
    expect(contract.springs.map((spring) => spring.name)).toEqual(['standard', 'snappy']);
    for (const spring of contract.springs) {
      const mine = ours[spring.name];
      expect([mine.response, mine.bounce]).toEqual([spring.response_ms, spring.bounce]);
      expect(mine.dampingRatio).toBeCloseTo(spring.damping_ratio, 6);
      expect(mine.stiffness).toBeCloseTo(spring.stiffness, 2);
      expect(Math.abs(mine.settles() - spring.settles_ms)).toBeLessThanOrEqual(1);
      for (const [ms, at] of spring.at) expect(Math.abs(mine.at(ms) - at), `${spring.name} at ${ms} ms`).toBeLessThan(0.002);
    }
  });

  /** Where a `linear()` curve is, at a share of its time, as the browser draws it. */
  function drawn(css: string, share: number): number {
    const stops = /^linear\((.*)\)$/.exec(css)![1].split(',').map((stop) => stop.trim().split(' '));
    const points = stops.map(([value, at], index): [number, number] => [
      at ? Number.parseFloat(at) / 100 : index === 0 ? 0 : 1,
      Number(value),
    ]);
    const next = points.findIndex(([at]) => at >= share);
    if (next <= 0) return points[0][1];
    const [[from, a], [to, b]] = [points[next - 1], points[next]];
    return a + ((b - a) * (share - from)) / (to - from);
  }

  it('are drawn as they are where the browser has linear()', () => {
    for (const spring of contract.springs) {
      const pace = springPace(spring.name === 'standard' ? 'spring' : 'snappy', true);
      expect(pace.ms).toBe(ours[spring.name].settles());
      for (const [ms, at] of spring.at.filter(([ms]) => ms <= pace.ms)) {
        expect(Math.abs(drawn(pace.css, ms / pace.ms) - at), `${spring.name} at ${ms} ms`).toBeLessThan(0.006);
        expect(pace.at(ms / pace.ms)).toBeCloseTo(ours[spring.name].at(ms), 9);
      }
      expect(drawn(pace.css, 1)).toBe(1);
    }
  });

  it("are Misty's Fluid over their response where it has none", () => {
    const pace = springPace('spring', false);
    expect([pace.ms, pace.css]).toEqual([340, token('motion-ease-fluid')]);
    expect(pace.at(0.5)).toBeGreaterThan(0.85);
  });
});

describe('the curves', () => {
  it('follow cubic-bezier', () => {
    const linear = cubicBezier(0, 0, 1, 1);
    for (const t of [0, 0.25, 0.5, 0.75, 1]) expect(linear(t)).toBeCloseTo(t, 5);
    const fluid = cubicBezier(...bezier('motion-ease-fluid'));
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
    expect(cubicBezier(...bezier('motion-ease-exit'))(0.5)).toBeLessThan(0.4);
  });

  it('come from the tokens, which say when one is missing', () => {
    expect(amount('movement-page-rise')).toBe(24);
    expect(() => amount('movement-nothing')).toThrow('no token movement-nothing');
    expect(() => amount('motion-ease-fluid')).toThrow('is no number');
    expect(() => bezier('movement-fade')).toThrow('is no curve');
  });
});

/** How a move reads in the table: where from, how much later, and how it gets there. */
function said(move: Move | null) {
  const paceOf = (pace?: Pace) => (pace ? (pace.name ?? `${pace.ms} ${pace.css === token('motion-ease-exit') ? 'exit' : 'fluid'}`) : undefined);
  if (!move) return null;
  const words = { x: move.x, y: move.y, scale: move.scale, by: paceOf(move.pace), fade: paceOf(move.fade), delay: move.delay };
  return Object.fromEntries(Object.entries(words).filter(([, value]) => value !== undefined));
}
const pair = ({ comes, goes }: { comes: Move | null; goes: Move | null }) => [said(comes), said(goes)];

describe('each row of docs/ui.md, "Movement"', () => {
  const lively = planOf('lively');
  const calm = planOf('calm');
  const LEFT = { fade: '90 exit' };

  it('a place, and its mark', () => {
    expect(pair(lively.place)).toEqual([{ y: 24, by: 'spring', fade: '140 fluid' }, LEFT]);
    // Further up the list it comes from above; in Calm it comes the same way from either side.
    expect(said(facing(lively.place.comes, -1))).toMatchObject({ y: -24 });
    expect(pair(calm.place)).toEqual([{ y: 8, by: '180 fluid', fade: '180 fluid' }, LEFT]);
    expect(said(facing(calm.place.comes, -1))).toMatchObject({ y: 8 });
    expect(lively.mark?.name).toBe('spring');
    expect(calm.mark?.ms).toBe(180);
  });

  it('a page opened from a cover, and Back', () => {
    expect(lively.flight?.name).toBe('spring');
    expect(said(lively.stage!.part)).toEqual({ y: 20, by: 'spring', fade: '140 fluid' });
    expect(lively.stage!.step).toBe(40);
    expect(said(lively.rest)).toEqual({ fade: '140 fluid' });
    expect(said(lively.back.comes)).toEqual({ y: -24, by: 'spring', fade: '140 fluid' });
    expect([calm.flight, calm.stage]).toEqual([null, null]);
    expect(said(calm.back.comes)).toEqual({ fade: '120 fluid' });
  });

  it('a section of a panel', () => {
    expect(pair(lively.section)).toEqual([
      { x: 32, by: 'spring', fade: '140 fluid' },
      { x: -16, by: '90 exit', fade: '90 exit' },
    ]);
    expect(said(facing(lively.section.goes, -1))).toMatchObject({ x: 16 });
    expect(pair(calm.section)).toEqual([
      { x: 8, by: '120 fluid', fade: '120 fluid' },
      { x: -4, by: '120 fluid', fade: '120 fluid' },
    ]);
  });

  it('a list shown the first time, and rows that change', () => {
    expect([lively.list!.count, lively.list!.step]).toEqual([14, 24]);
    expect(said(lively.list!.row)).toEqual({ y: 16, by: 'spring', fade: '140 fluid' });
    expect(said(lively.list!.cover)).toMatchObject({ y: 16, scale: 0.97 });
    expect(calm.list).toBeNull();
    expect(lively.rows.glide?.name).toBe('spring');
    expect(pair(lively.rows)).toEqual([{ scale: 0.97, by: 'spring', fade: '140 fluid' }, LEFT]);
    expect(calm.rows.glide?.ms).toBe(180);
    expect(pair(calm.rows)).toEqual([{ scale: 0.97, by: '180 fluid', fade: '180 fluid' }, LEFT]);
    expect([lively.drag.scale, calm.drag.scale]).toEqual([1.03, 1.03]);
  });

  it('what is held down, pointed at and given', () => {
    expect([lively.press.scale, lively.press.up?.name]).toEqual([0.95, 'snappy']);
    expect([calm.press.scale, calm.press.up?.ms]).toEqual([0.98, amount('motion-dur-0')]);
    expect(lively.hover).toMatchObject({ lift: 4, scale: 1.02, button: 0.8 });
    expect(lively.hover.pace?.name).toBe('snappy');
    expect(calm.hover).toMatchObject({ lift: 2, scale: 1, button: 1 });
    expect(lively.pop).toMatchObject({ given: 1.3, taken: 0.8, fade: null });
    expect([calm.pop.pace, calm.pop.fade?.ms]).toEqual([null, amount('motion-dur-1')]);
    expect([lively.swap?.name, calm.swap?.ms]).toEqual(['snappy', amount('motion-dur-1')]);
  });

  it('menus, sheets and notices', () => {
    const small = { scale: 0.96, by: '90 exit', fade: '90 exit' };
    const grown = { scale: 0.96, by: '180 fluid', fade: '180 fluid' };
    expect(pair(lively.popup)).toEqual([{ scale: 0.92, by: 'spring', fade: '140 fluid' }, small]);
    expect(pair(lively.sheet)).toEqual([{ y: 16, scale: 0.92, by: 'spring', fade: '140 fluid' }, small]);
    expect([lively.sheet.dim?.ms, lively.sheet.low?.comes.name, lively.sheet.low?.goes.ms]).toEqual([140, 'spring', 200]);
    expect(pair(calm.popup)).toEqual([grown, LEFT]);
    expect(pair(calm.sheet)).toEqual([grown, LEFT]);
    expect(calm.sheet.low).toBeNull();
    expect(said(lively.notice.comes)).toEqual({ y: -24, by: 'snappy', fade: '140 fluid' });
    expect(said(calm.notice.comes)).toEqual({ y: -8, by: '180 fluid', fade: '180 fluid' });
  });

  it('Now Playing, the next song and the player', () => {
    expect(pair(calm.nowPlaying)).toEqual([
      { y: 32, by: '240 fluid', fade: '240 fluid' },
      { y: 24, by: '200 exit', fade: '200 exit' },
    ]);
    expect(said(lively.nowPlaying.goes)).toEqual(LEFT);
    expect(pair(lively.song.art)).toEqual([
      { x: 72, scale: 0.9, by: 'spring', fade: '140 fluid' },
      { x: -72, scale: 0.9, by: 'spring', fade: '140 fluid' },
    ]);
    expect(said(facing(lively.song.art.comes, -1))).toMatchObject({ x: -72 });
    expect(said(lively.song.cover.comes)).toEqual({ x: 12, by: 'spring', fade: '140 fluid' });
    expect(said(lively.song.names.comes)).toEqual({ x: 12, by: 'spring', fade: '140 fluid', delay: 30 });
    expect(said(calm.song.names.comes)).toEqual({ fade: `${amount('motion-dur-3')} fluid` });
    expect([lively.backdrop?.ms, calm.backdrop?.ms]).toEqual([amount('motion-dur-4'), amount('motion-dur-4')]);
    expect([lively.paused.scale, lively.paused.pace?.name, calm.paused.pace?.ms]).toEqual([0.88, 'spring', amount('motion-dur-3')]);
    expect([lively.player.edge, lively.player.comes?.pace?.name]).toEqual([true, 'spring']);
    expect([calm.player.edge, calm.player.comes?.y]).toEqual([false, 8]);
    expect(said(lively.window)).toEqual({ scale: 0.9, by: 'spring', fade: '140 fluid' });
    expect(said(calm.window)).toEqual({ fade: '180 fluid' });
  });

  it('numbers, what was loading, and colours', () => {
    for (const plan of [lively, calm]) {
      expect(plan.value?.ms).toBe(240);
      expect(said(plan.loaded)).toEqual({ fade: '140 fluid' });
      expect(plan.colours?.ms).toBe(amount('motion-dur-4'));
    }
  });
});

/** Every move, pace and number of a plan, by where it is in it. */
function each(plan: Plan, visit: (path: string, value: unknown) => void) {
  const walk = (path: string, value: unknown) => {
    visit(path, value);
    if (value && typeof value === 'object') for (const [key, inner] of Object.entries(value)) walk(`${path}.${key}`, inner);
  };
  for (const [key, value] of Object.entries(plan)) walk(key, value);
}

describe('less, and none', () => {
  it('only fades where less movement is asked for, and no longer than dur-1', () => {
    each(planOf('fades'), (path, value) => {
      const key = path.split('.').pop()!;
      if (['x', 'y', 'pace'].includes(key)) expect(value ?? null, path).toBeNull();
      if (['scale', 'given', 'taken', 'button'].includes(key)) expect(value, path).toBe(1);
      if (key === 'ms') expect(value, path).toBeLessThanOrEqual(amount('motion-dur-1'));
    });
    expect(said(planOf('fades').back.comes)).toEqual({ fade: '120 fluid' });
    expect(pair(planOf('fades').section)).toEqual([{ fade: '120 fluid' }, { fade: '90 exit' }]);
  });

  it('changes everything at once with Animations off', () => {
    each(planOf('none'), (path, value) => {
      const key = path.split('.').pop()!;
      if (['pace', 'fade', 'comes', 'goes', 'glide', 'down', 'up', 'dim'].includes(key)) expect(value, path).toBeNull();
      if (['scale', 'given', 'taken', 'button'].includes(key)) expect(value, path).toBe(1);
      expect(key, path).not.toBe('ms');
    });
  });

  it('never lasts half a second, but for the colours', () => {
    for (const level of LEVELS) {
      const { backdrop: _, colours: __, ...rest } = planOf(level);
      each(rest as Plan, (path, value) => {
        if (path.endsWith('.ms')) expect(value, `${level} ${path}`).toBeLessThanOrEqual(500);
      });
    }
  });
});

describe('what runs of it', () => {
  it('has a move and its fade in one animation, each on its own pace', () => {
    const { frames, ms } = framesOf(planOf('lively').place.comes!);
    const spring = springPace('spring', true);
    expect(ms).toBe(spring.ms);
    expect(frames).toEqual([
      { offset: 0, translate: '0px 24px', scale: '1', easing: spring.css },
      { offset: 0, opacity: 0, easing: token('motion-ease-fluid') },
      { offset: 140 / spring.ms, opacity: 1 },
      { offset: 1, translate: '0px 0px', scale: '1' },
      { offset: 1, opacity: 1 },
    ]);
    expect(framesOf({})).toEqual({ frames: [], ms: 0 });
    // What does not fade is there from its first frame.
    expect(framesOf({ y: 300, pace: spring }).frames.some((frame) => 'opacity' in frame)).toBe(false);
  });

  it('reads where something is drawn, so that it turns round from there', () => {
    expect(drawnAt({ translate: 'none', scale: 'none', opacity: '1' })).toEqual({ x: 0, y: 0, scale: 1, opacity: 1 });
    expect(drawnAt({ translate: '12px', scale: '0.96', opacity: '0.4' })).toEqual({ x: 12, y: 0, scale: 0.96, opacity: 0.4 });
    expect(drawnAt({ translate: '-3.5px 18px', scale: '1', opacity: '0' })).toEqual({ x: -3.5, y: 18, scale: 1, opacity: 0 });
  });

  it('gives the styles each pace as they write one, and nothing where nothing moves', () => {
    const value = (css: string, name: string) => new RegExp(`--mv-${name}:([^;]*);`).exec(css)?.[1];
    const lively = movementCss(planOf('lively'));
    expect(value(lively, 'spring')).toMatch(/^473ms linear\(0, /);
    expect(value(lively, 'press-up')).toBe('var(--mv-snappy)');
    expect(value(lively, 'press-down')).toBe(`${amount('motion-dur-0')}ms ${token('motion-ease-fluid')}`);
    expect([value(lively, 'lift'), value(lively, 'grow'), value(lively, 'low-rise')]).toEqual(['-4px', '1.02', '100%']);
    const calm = movementCss(planOf('calm'));
    expect([value(calm, 'lift'), value(calm, 'popup-from'), value(calm, 'low-from'), value(calm, 'low-clear')]).toEqual(['-2px', '0.96', '0.96', '0']);
    const none = movementCss(planOf('none'));
    for (const name of ['press-up', 'hover', 'swap', 'popup-in', 'popup-fade', 'popup-out', 'sheet-in', 'sheet-out', 'glide', 'value', 'loaded', 'lines']) {
      expect(value(none, name), name).toBe('0s');
    }
    const fades = movementCss(planOf('fades'));
    expect([value(fades, 'popup-in'), value(fades, 'popup-from'), value(fades, 'lift')]).toEqual(['0s', '1', '0px']);
    expect(value(fades, 'popup-fade')).toBe(`160ms ${token('motion-ease-fluid')}`);
    // Every level says the same things, so that no style is left without one.
    const names = (css: string) => [...css.matchAll(/--mv-([a-z-]+):/g)].map(([, name]) => name);
    for (const level of LEVELS) expect(names(movementCss(planOf(level)))).toEqual(names(lively));
  });

  it('lets a sheet go that was pulled far, or quickly', () => {
    expect(letsGo(200, 600, 0)).toBe(true);
    expect(letsGo(100, 600, 0)).toBe(false);
    expect(letsGo(60, 600, 0.9)).toBe(true);
    // A touch that slips, and one that is on its way back up.
    expect(letsGo(4, 600, 2)).toBe(false);
    expect(letsGo(300, 600, -0.4)).toBe(false);
    // A finger that rested before it let go did not throw it.
    expect(letsGo(60, 600, 0.9, 120)).toBe(false);
    expect(letsGo(200, 600, -0.4, 120)).toBe(true);
  });
});
