// How the page moves (ADR-0056; docs/ui.md, "Movement"). This is the one place that says, for each level of
// Settings › Appearance › Animations, what every movement is: how far it goes, how long it takes and on which
// curve. Its numbers are the design tokens' (`movement`, `switching`, `motion`), with the table's few that are
// no tokens below, and no view has one of its own. A view asks for a movement in one of two ways:
//
// * in its style, for what a state, the pointer or a press moves: the custom properties `movementCss` makes
//   (`--mv-…`), which Theme keeps in the page for the level in force;
// * in its script, for what comes and goes: the plan's moves (`plan()`), which `come`, `leaving`, `cascade`,
//   `glides`, the rows (./rows.ts) and the covers' flights (./flight.ts) run as Web Animations.
//
// Only opacity and transforms move (ADR-0045 §2), so the compositor runs all of it, and a movement belongs to
// what is there already: nothing waits for one, and the page takes clicks, keys and scrolling from its first
// frame. That, and turning round from where it is, is why none of this is a view transition of the browser's:
// one holds the page's frames and its clicks while it runs, and the next one ends it with a jump.

import type { AnimationConfig } from 'svelte/animate';
import type { TransitionConfig } from 'svelte/transition';
import type { Animations } from './core/types';
import { amount, bezier, token } from './tokens';

// ---- the level ------------------------------------------------------------------------------------

/** What moves, once everything that has a say is heard (`jf_tokens::moving::Movement`). */
export type Movement =
  /** Springs, and lists that come in one after another. */
  | 'lively'
  /** Short, soft movements on Misty's curves. */
  | 'calm'
  /** Less movement was asked for: short fades, and nothing travels. */
  | 'fades'
  /** Every change shows at once. */
  | 'none';

/** What the setting comes to when the system asks for less movement (`prefers-reduced-motion`), has its
 *  animations turned off altogether (no browser says so), or Reduce Motion and Transparency is on. */
export function movementOf(animations: Animations, systemLess: boolean, systemNone: boolean, reduce: boolean): Movement {
  if (animations === 'off' || systemNone) return 'none';
  if (systemLess || reduce) return 'fades';
  return animations;
}

// ---- curves ---------------------------------------------------------------------------------------

type Easing = (t: number) => number;

/** A CSS cubic-bezier(x1, y1, x2, y2) as an easing function of t in 0..1. */
export function cubicBezier(x1: number, y1: number, x2: number, y2: number): Easing {
  const cx = 3 * x1;
  const bx = 3 * (x2 - x1) - cx;
  const ax = 1 - cx - bx;
  const cy = 3 * y1;
  const by = 3 * (y2 - y1) - cy;
  const ay = 1 - cy - by;
  const x = (s: number) => ((ax * s + bx) * s + cx) * s;
  const y = (s: number) => ((ay * s + by) * s + cy) * s;
  const dx = (s: number) => (3 * ax * s + 2 * bx) * s + cx;
  return (t) => {
    if (t <= 0) return 0;
    if (t >= 1) return 1;
    // Newton's method, then bisection where the slope is too flat.
    let s = t;
    for (let i = 0; i < 8; i++) {
      const error = x(s) - t;
      if (Math.abs(error) < 1e-6) return y(s);
      const slope = dx(s);
      if (Math.abs(slope) < 1e-6) break;
      s -= error / slope;
    }
    let lo = 0;
    let hi = 1;
    s = t;
    for (let i = 0; i < 40 && hi - lo > 1e-7; i++) {
      if (x(s) < t) lo = s;
      else hi = s;
      s = (lo + hi) / 2;
    }
    return y(s);
  };
}

/** A spring as Apple writes one (`jf_tokens::moving::Spring`): how long it takes to answer (ms), and how much
 *  it bounces (0: not at all). tests/contract/movement.json holds both of ours to the core's. */
export class Spring {
  constructor(
    readonly response: number,
    readonly bounce: number,
  ) {}

  get dampingRatio(): number {
    return 1 - this.bounce;
  }

  /** With a mass of 1, in 1/s². */
  get stiffness(): number {
    return ((2 * Math.PI) / (this.response / 1000)) ** 2;
  }

  /** Where it is `ms` after it started from rest at 0 towards 1: past 1 while it bounces. */
  at(ms: number): number {
    if (ms <= 0) return 0;
    const t = ms / 1000;
    const omega = (2 * Math.PI) / (this.response / 1000);
    const zeta = Math.min(1, Math.max(0.05, this.dampingRatio));
    if (zeta >= 1) return 1 - Math.exp(-omega * t) * (1 + omega * t);
    const root = Math.sqrt(1 - zeta * zeta);
    const damped = omega * root;
    return 1 - Math.exp(-zeta * omega * t) * (Math.cos(damped * t) + (zeta / root) * Math.sin(damped * t));
  }

  /** From when on it is never further than a thousandth from its end, ms. */
  settles(): number {
    let last = 0;
    for (let ms = 0; ms < 3000; ms += 1) if (Math.abs(this.at(ms) - 1) > 0.001) last = ms;
    return last + 1;
  }

  /** The spring as CSS `linear()` over the time it takes to settle, its points closer together where it is
   *  quick. */
  css(points = 40): string {
    const length = this.settles();
    const stops = Array.from({ length: points + 1 }, (_, i) => {
      const share = (i / points) ** 1.4;
      const value = i === points ? 1 : this.at(share * length);
      return `${+value.toFixed(4)}${i === 0 || i === points ? '' : ` ${+(share * 100).toFixed(2)}%`}`;
    });
    return `linear(${stops.join(', ')})`;
  }
}

/** For pages, panels, sheets, rows and everything that travels. */
export const STANDARD = new Spring(amount('movement-response'), amount('movement-bounce'));
/** For small things under a finger or a pointer. */
export const SNAPPY = new Spring(amount('movement-snappy-response'), amount('movement-snappy-bounce'));

/** How long something takes, and on which curve: for CSS and Web Animations, and as a function. */
export interface Pace {
  readonly ms: number;
  readonly css: string;
  /** Where it is at a share of its time, 0 to 1. */
  readonly at: Easing;
  /** The custom property that has it, for the two springs, whose curves are long. */
  readonly name?: 'spring' | 'snappy';
}

function curve(name: string, ms: number): Pace {
  return { ms, css: token(name), at: cubicBezier(...bezier(name)) };
}
const fluid = (ms: number) => curve('motion-ease-fluid', ms);
const exit = (ms: number) => curve('motion-ease-exit', ms);

/** Whether the browser has `linear()` (Chrome and Edge 113, Firefox 112, Safari 17.2). */
function hasLinear(): boolean {
  return typeof CSS === 'undefined' || typeof CSS.supports !== 'function' || CSS.supports('animation-timing-function', 'linear(0, 1)');
}

/** A spring's pace: its `linear()` curve, or where the browser has none Misty's Fluid over its response. */
export function springPace(name: 'spring' | 'snappy', linear = hasLinear()): Pace {
  const spring = name === 'spring' ? STANDARD : SNAPPY;
  if (!linear) return { ...fluid(spring.response), name };
  const ms = spring.settles();
  return { ms, css: spring.css(), at: (t) => (t >= 1 ? 1 : spring.at(t * ms)), name };
}

// ---- the plan -------------------------------------------------------------------------------------

/** The numbers of the table in docs/ui.md, "Movement", that are no tokens: what Calm rises and drops (px)
 *  and what its menus and sheets grow from, which both levels' go to; how far Now Playing rises and sinks in
 *  Calm; what a cover's Play button springs in from, and a heart that is taken away shrinks to; how far the
 *  names of the next song come (px), and how much later than its artwork (ms). */
const CALM_RISE = 8;
const CALM_GROW = 0.96;
const CALM_STAGE_RISE = 32;
const CALM_STAGE_SINK = 24;
const SHRUNK = 0.8;
const NAMES_SHIFT = 12;
const NAMES_LATE = 30;
/** The mini player and Desktop Lyrics grow from this. */
const WINDOW_FROM = 0.9;
/** A word as it is sung (docs/ui.md, "The lyrics' menu, and words one by one"). */
const WORD = { rise: 0.06, least: 300, grow: 1.08, letter: 0.5 } as const;

/** What something that comes is at first, or one that goes is in the end; how it gets from there to its place,
 *  or there from it; and its fade beside that. */
export interface Move {
  /** px: for way 1 where a move has two (`facing`). */
  readonly x?: number;
  readonly y?: number;
  readonly scale?: number;
  /** Nothing travels without one. */
  readonly pace?: Pace;
  /** From nothing to full as it comes, and back as it goes; it stays opaque without one. */
  readonly fade?: Pace;
  /** ms before it starts. */
  readonly delay?: number;
  /** The same whichever way it goes. */
  readonly oneWay?: boolean;
}

/** One that comes in the place of one that goes; `null`: at once. */
export interface Change {
  readonly comes: Move | null;
  readonly goes: Move | null;
}

/** Each row of the table in docs/ui.md, "Movement", for one level. */
export interface Plan {
  readonly movement: Movement;
  /** How whatever has no way of its own to go fades out. */
  readonly gone: Move | null;
  /** A place chosen, or a page opened from a row or a name. Way 1: further down the list of places. */
  readonly place: Change;
  /** Back to the page underneath, where no cover goes back to its place. */
  readonly back: Change;
  /** A section of a panel, tabs anywhere. Way 1: its tab is further right. */
  readonly section: Change;
  /** The mark of a choice: of a place or a tab. */
  readonly mark: Pace | null;
  /** A cover growing into the page it opens, the player's artwork into Now Playing's, and both back. */
  readonly flight: Pace | null;
  /** What comes one after another beside it: a page's name and buttons, Now Playing's parts. */
  readonly stage: { readonly part: Move; readonly step: number } | null;
  /** What shows beside them at once: the rest of such a page, Now Playing's backdrop. */
  readonly rest: Move | null;
  /** A list or covers shown the first time: how many come one after another, and how. */
  readonly list: { readonly count: number; readonly step: number; readonly row: Move; readonly cover: Move } | null;
  /** Rows added, removed, sorted, moved: how the others glide, and how one comes and goes. */
  readonly rows: Change & { readonly glide: Pace | null };
  /** A row that is dragged. */
  readonly drag: { readonly scale: number; readonly pace: Pace | null };
  /** A button or a cover held down. */
  readonly press: { readonly scale: number; readonly down: Pace | null; readonly up: Pace | null };
  /** A cover pointed at, and what its Play button springs in from. */
  readonly hover: { readonly lift: number; readonly scale: number; readonly pace: Pace | null; readonly button: number };
  /** A heart, a tick: how far the new shape grows before it springs back, how far one taken away shrinks; or how
   *  the shapes crossfade. */
  readonly pop: { readonly given: number; readonly taken: number; readonly pace: Pace | null; readonly fade: Pace | null };
  /** Shapes that change into each other: play and pause, a switch's knob. */
  readonly swap: Pace | null;
  /** A menu, a popover. */
  readonly popup: Change;
  /** A sheet or a dialog, and the window under it, which dims. `low`: one at a phone's lower edge comes up
   *  from below it, and goes back there. */
  readonly sheet: Change & { readonly dim: Pace | null; readonly low: { readonly comes: Pace; readonly goes: Pace } | null };
  /** A notice at the window's top edge. */
  readonly notice: Change;
  /** Now Playing, where its artwork does not fly. */
  readonly nowPlaying: Change;
  /** The next song: its artwork in Now Playing, its cover in the player, and its names in both. Way 1: Next. */
  readonly song: { readonly art: Change; readonly cover: Change; readonly names: Change };
  /** A new song's backdrop over the last one's. */
  readonly backdrop: Pace | null;
  /** The artwork while paused. */
  readonly paused: { readonly scale: number; readonly pace: Pace | null };
  /** The player when the first song starts and when the queue ends; `edge`: from below the window's edge. */
  readonly player: Change & { readonly edge: boolean };
  /** The mini player, Desktop Lyrics. */
  readonly window: Move | null;
  /** A number or a bar that changes. */
  readonly value: Pace | null;
  /** What was loading, in the place of its placeholder. */
  readonly loaded: Move | null;
  /** The colours of a new theme, accent or appearance. */
  readonly colours: Pace | null;
  /** The lyrics' lines as they move on to the next: each `step` after the one above it. */
  readonly lines: { readonly pace: Pace; readonly step: number } | null;
  /** A word as it is sung (ADR-0059): how far it rises, of the text's size, over its own length but at `least`
   *  this long (ms); and how large the letters of a long note grow, each in a `letter`'s share of it. */
  readonly word: { readonly rise: number; readonly least: number; readonly grow: number; readonly letter: number } | null;
}

const AT_ONCE: Change = { comes: null, goes: null };
const STILL = { scale: 1, pace: null } as const;

/** Nothing that travels: what Animations Off and a wish for less movement have in common. */
const STANDING = {
  mark: null,
  flight: null,
  stage: null,
  rest: null,
  list: null,
  drag: STILL,
  press: { scale: 1, down: null, up: null },
  hover: { lift: 0, scale: 1, pace: null, button: 1 },
  pop: { given: 1, taken: 1, pace: null, fade: null },
  swap: null,
  paused: STILL,
  value: null,
  lines: null,
  word: null,
} as const;

/** The plan of a level. */
export function planFor(movement: Movement, linear = hasLinear()): Plan {
  if (movement === 'none') {
    return {
      ...STANDING,
      movement,
      gone: null,
      place: AT_ONCE,
      back: AT_ONCE,
      section: AT_ONCE,
      rows: { ...AT_ONCE, glide: null },
      popup: AT_ONCE,
      sheet: { ...AT_ONCE, dim: null, low: null },
      notice: AT_ONCE,
      nowPlaying: AT_ONCE,
      song: { art: AT_ONCE, cover: AT_ONCE, names: AT_ONCE },
      backdrop: null,
      player: { ...AT_ONCE, edge: false },
      window: null,
      loaded: null,
      colours: null,
    };
  }

  const gone = exit(amount('movement-fade-out'));
  const goes: Move = { fade: gone };
  const brief = fluid(amount('motion-dur-1'));

  if (movement === 'fades') {
    // Each switch is a fade of its own length, at most dur-1 (ADR-0045).
    const fade = (length: number): Change => ({ comes: { fade: fluid(Math.min(length, brief.ms)) }, goes });
    const at = fade(brief.ms);
    return {
      ...STANDING,
      movement,
      gone: goes,
      place: at,
      back: fade(amount('switching-page-back')),
      section: fade(amount('switching-pane')),
      rows: { ...at, glide: null },
      popup: at,
      sheet: { ...at, dim: brief, low: null },
      notice: at,
      nowPlaying: at,
      song: { art: at, cover: at, names: AT_ONCE },
      backdrop: brief,
      player: { ...at, edge: false },
      window: at.comes,
      loaded: at.comes,
      colours: brief,
    };
  }

  const colours = fluid(amount('motion-dur-4'));
  const value = fluid(amount('motion-dur-2'));
  const fade = fluid(amount('movement-fade'));
  const small = amount('movement-cascade-scale');

  if (movement === 'calm') {
    const page = fluid(amount('switching-page-in'));
    const popup = fluid(amount('switching-popup'));
    const pane = fluid(amount('switching-pane'));
    const opens = fluid(amount('switching-now-playing-open'));
    const closes = exit(amount('switching-now-playing-close'));
    const song = fluid(amount('motion-dur-3'));
    const press = fluid(amount('motion-dur-0'));
    const shift = amount('movement-section-shift-calm');
    const grows: Move = { scale: CALM_GROW, pace: popup, fade: popup };
    const crossfade: Change = { comes: { fade: song }, goes: { fade: song } };
    // A picture stays as it is while the next one comes over it: fading, both would show what is behind them.
    const over: Change = { comes: { fade: song }, goes: { fade: { ...song, at: (t) => (t < 1 ? 0 : 1) } } };
    const near = (y: number): Change => ({ comes: { y, pace: page, fade: page }, goes: { y, pace: page, fade: page } });
    return {
      movement,
      gone: goes,
      place: { comes: { y: CALM_RISE, pace: page, fade: page, oneWay: true }, goes },
      back: { comes: { fade: fluid(amount('switching-page-back')) }, goes },
      section: { comes: { x: shift, pace: pane, fade: pane }, goes: { x: -shift / 2, pace: pane, fade: pane } },
      mark: page,
      flight: null,
      stage: null,
      rest: null,
      list: null,
      rows: { glide: page, comes: { scale: small, pace: page, fade: page }, goes },
      drag: { scale: amount('movement-drag-scale'), pace: page },
      press: { scale: amount('movement-press-scale-calm'), down: press, up: press },
      hover: { lift: amount('movement-hover-lift-calm'), scale: 1, pace: brief, button: 1 },
      pop: { given: 1, taken: 1, pace: null, fade: brief },
      swap: brief,
      popup: { comes: grows, goes },
      sheet: { comes: grows, goes, dim: popup, low: null },
      notice: near(-CALM_RISE),
      nowPlaying: {
        comes: { y: CALM_STAGE_RISE, pace: opens, fade: opens },
        goes: { y: CALM_STAGE_SINK, pace: closes, fade: closes },
      },
      song: { art: over, cover: over, names: crossfade },
      backdrop: colours,
      paused: { scale: amount('player-artwork-paused-scale'), pace: song },
      player: { ...near(CALM_RISE), edge: false },
      window: { fade: page },
      value,
      loaded: { fade },
      colours,
      lines: { pace: song, step: 0 },
      word: null,
    };
  }

  const spring = springPace('spring', linear);
  const snappy = springPace('snappy', linear);
  const far = amount('movement-page-rise');
  const shift = amount('movement-section-shift');
  const rise = amount('movement-cascade-rise');
  const drop = amount('movement-notice-shift');
  const aside = amount('movement-song-shift');
  const leaves = amount('movement-song-scale');
  const part: Move = { y: amount('movement-stage-rise'), pace: spring, fade };
  const sinks = exit(amount('switching-now-playing-close'));
  return {
    movement,
    gone: goes,
    place: { comes: { y: far, pace: spring, fade }, goes },
    back: { comes: { y: -far, pace: spring, fade }, goes },
    section: { comes: { x: shift, pace: spring, fade }, goes: { x: -shift / 2, pace: gone, fade: gone } },
    mark: spring,
    flight: spring,
    stage: { part, step: amount('movement-stage-step') },
    rest: { fade },
    list: {
      count: amount('movement-cascade-rows'),
      step: amount('movement-cascade-step'),
      row: { y: rise, pace: spring, fade },
      cover: { y: rise, scale: small, pace: spring, fade },
    },
    rows: { glide: spring, comes: { scale: small, pace: spring, fade }, goes },
    drag: { scale: amount('movement-drag-scale'), pace: spring },
    press: { scale: amount('movement-press-scale'), down: fluid(amount('motion-dur-0')), up: snappy },
    hover: { lift: amount('movement-hover-lift'), scale: amount('movement-hover-scale'), pace: snappy, button: SHRUNK },
    pop: { given: amount('movement-pop-scale'), taken: SHRUNK, pace: snappy, fade: null },
    swap: snappy,
    popup: { comes: { scale: amount('movement-sheet-scale'), pace: spring, fade }, goes: { scale: CALM_GROW, pace: gone, fade: gone } },
    sheet: {
      comes: { scale: amount('movement-sheet-scale'), y: amount('movement-sheet-rise'), pace: spring, fade },
      goes: { scale: CALM_GROW, pace: gone, fade: gone },
      dim: fade,
      low: { comes: spring, goes: sinks },
    },
    notice: { comes: { y: -drop, pace: snappy, fade }, goes: { y: -drop, pace: gone, fade: gone } },
    nowPlaying: { comes: part, goes },
    song: {
      art: { comes: { x: aside, scale: leaves, pace: spring, fade }, goes: { x: -aside, scale: leaves, pace: spring, fade } },
      cover: { comes: { x: NAMES_SHIFT, pace: spring, fade }, goes: { x: -NAMES_SHIFT, pace: spring, fade } },
      names: {
        comes: { x: NAMES_SHIFT, pace: spring, fade, delay: NAMES_LATE },
        goes: { x: -NAMES_SHIFT, pace: gone, fade: gone },
      },
    },
    backdrop: colours,
    paused: { scale: amount('player-artwork-paused-scale'), pace: spring },
    player: { comes: { pace: spring, fade }, goes: { pace: sinks, fade: sinks }, edge: true },
    window: { scale: WINDOW_FROM, pace: spring, fade },
    value,
    loaded: { fade },
    colours,
    lines: { pace: spring, step: amount('lyrics-stagger') },
    word: WORD,
  };
}

let inForce = planFor('lively');

/** What the page's movements are now. Read when one starts: a level chosen meanwhile is the next one's. */
export function plan(): Plan {
  return inForce;
}

/** Another level is in force (Theme, which also keeps `movementCss` in the page). */
export function setMovement(movement: Movement): Plan {
  if (movement !== inForce.movement) inForce = planFor(movement);
  return inForce;
}

/** What the styles ask for, as custom properties: a pace is `<time> <curve>`, to stand in a `transition` after
 *  what moves; without one, `0s`. */
export function movementCss(p: Plan): string {
  const pace = (at: Pace | null | undefined) => (at ? (at.name ? `var(--mv-${at.name})` : `${at.ms}ms ${at.css}`) : '0s');
  const springs = (['spring', 'snappy'] as const).map((name): [string, string] => {
    const at = springPace(name);
    return [name, `${at.ms}ms ${at.css}`];
  });
  const values: [string, string | number][] = [
    ...springs,
    ['press', p.press.scale],
    ['press-down', pace(p.press.down)],
    ['press-up', pace(p.press.up)],
    ['lift', `${-p.hover.lift}px`],
    ['grow', p.hover.scale],
    ['hover', pace(p.hover.pace)],
    ['button', p.hover.button],
    ['swap', pace(p.swap)],
    ['crossfade', pace(p.pop.fade)],
    ['popup-from', p.popup.comes?.scale ?? 1],
    ['popup-in', pace(p.popup.comes?.pace)],
    ['popup-fade', pace(p.popup.comes?.fade)],
    ['popup-to', p.popup.goes?.scale ?? 1],
    ['popup-out', pace(p.popup.goes?.fade)],
    ['sheet-from', p.sheet.comes?.scale ?? 1],
    ['sheet-rise', `${p.sheet.comes?.y ?? 0}px`],
    ['sheet-in', pace(p.sheet.comes?.pace)],
    ['sheet-fade', pace(p.sheet.comes?.fade)],
    ['sheet-dim', pace(p.sheet.dim)],
    ['low-from', p.sheet.low ? 1 : (p.sheet.comes?.scale ?? 1)],
    ['low-rise', p.sheet.low ? '100%' : '0%'],
    ['low-to', p.sheet.low ? 1 : (p.sheet.goes?.scale ?? 1)],
    ['low-clear', p.sheet.low ? 1 : 0],
    ['low-out', pace(p.sheet.low?.goes ?? p.sheet.goes?.fade)],
    ['paused', p.paused.scale],
    ['paused-pace', pace(p.paused.pace)],
    ['backdrop', pace(p.backdrop)],
    ['glide', pace(p.rows.glide)],
    ['drag', p.drag.scale],
    ['drag-pace', pace(p.drag.pace)],
    ['value', pace(p.value)],
    ['loaded', pace(p.loaded?.fade)],
    ['colours', pace(p.colours)],
    ['lines', pace(p.lines?.pace)],
    ['line-step', `${p.lines?.step ?? 0}ms`],
    ['word-rise', p.word ? `${-p.word.rise}em` : '0px'],
    ['word-grow', p.word?.grow ?? 1],
  ];
  return `:root{${values.map(([name, value]) => `--mv-${name}:${value};`).join('')}}`;
}

/** What a finger lets go of after pulling it down (a sheet on a phone) goes when it was pulled this share of
 *  its height, or quicker than this at the end (px/ms) and far enough to be meant. A finger that rested this
 *  long (ms) has no speed. */
const PULLED_SHARE = 0.25;
const PULLED_SPEED = 0.5;
const PULLED_LEAST = 12;
const RESTED = 50;

/** Whether a sheet `height` high goes, or else comes back up: let go `pulled` px down, `rested` ms after a
 *  finger last moved it, at `speed` px/ms. */
export function letsGo(pulled: number, height: number, speed: number, rested = 0): boolean {
  const last = rested > RESTED ? 0 : speed;
  return pulled >= PULLED_LEAST && last >= 0 && (pulled > height * PULLED_SHARE || last > PULLED_SPEED);
}

// ---- running a movement -----------------------------------------------------------------------------

/** `move` for the way it is for: -1 turns it round. */
export function facing(move: Move | null, way: number): Move | null {
  if (!move || move.oneWay || way >= 0) return move;
  return { ...move, x: move.x === undefined ? undefined : -move.x, y: move.y === undefined ? undefined : -move.y };
}

/** Where something is drawn now: mid-way through a movement, or at rest. */
export interface Drawn {
  x: number;
  y: number;
  scale: number;
  opacity: number;
}

/** Of the computed style: `translate` in px, `scale` the same both ways. */
export function drawnAt(style: { translate: string; scale: string; opacity: string }): Drawn {
  const [x, y] = style.translate === 'none' ? [] : style.translate.split(' ').map(Number.parseFloat);
  const scale = Number.parseFloat(style.scale);
  const opacity = Number.parseFloat(style.opacity);
  return { x: x || 0, y: y || 0, scale: Number.isFinite(scale) ? scale : 1, opacity: Number.isFinite(opacity) ? opacity : 1 };
}

/** The keyframes of `move` coming, and how long they take: what travels and the fade beside it each on its
 *  own pace, in one animation. */
export function framesOf(move: Move): { frames: Keyframe[]; ms: number } {
  const { pace, fade } = move;
  const ms = Math.max(pace?.ms ?? 0, fade?.ms ?? 0);
  const frames: (Keyframe & { offset: number })[] = [];
  if (ms === 0) return { frames, ms };
  if (pace) {
    const there = { translate: '0px 0px', scale: '1' };
    frames.push({ offset: 0, translate: `${move.x ?? 0}px ${move.y ?? 0}px`, scale: String(move.scale ?? 1), easing: pace.css });
    if (pace.ms < ms) frames.push({ offset: pace.ms / ms, ...there });
    frames.push({ offset: 1, ...there });
  }
  if (fade) {
    frames.push({ offset: 0, opacity: 0, easing: fade.css });
    if (fade.ms < ms) frames.push({ offset: fade.ms / ms, opacity: 1 });
    frames.push({ offset: 1, opacity: 1 });
  }
  return { frames: frames.sort((a, b) => a.offset - b.offset), ms };
}

/**
 * A sheet that has just been taken out of the page is drawn a moment longer as it goes (`plan().sheet`), and the
 * window under it gets its light back: the sheet's own element, over the page but of no more use to anyone.
 * (Keeping it in the page until it has gone would give back the old one, as it was left, when the same sheet is
 * asked for again meanwhile.) `low`: it lies at a phone's lower edge.
 */
export function sheetGoes(sheet: HTMLElement, low: boolean, scrolled: number) {
  const { goes, low: edge } = plan().sheet;
  const pace = (low && edge ? edge.goes : goes?.fade) ?? null;
  if (!pace) return;
  const scrim = document.createElement('div');
  scrim.className = 'scrim';
  for (const element of [scrim, sheet]) {
    element.inert = true;
    element.setAttribute('aria-hidden', 'true');
  }
  sheet.classList.add('gone');
  document.body.append(scrim, sheet);
  const body = sheet.querySelector('.body');
  if (body) body.scrollTop = scrolled;
  const pulled = sheet.style.getPropertyValue('--pulled') || '0px';
  const away: Keyframe[] =
    low && edge
      ? [{ translate: `0px ${pulled}` }, { translate: '0px 100%' }]
      : [{ opacity: 1, scale: '1' }, { opacity: 0, scale: String(goes?.scale ?? 1) }];
  const options: KeyframeAnimationOptions = { duration: pace.ms, easing: pace.css, fill: 'forwards' };
  const gone = () => {
    scrim.remove();
    sheet.remove();
  };
  scrim.animate([{ opacity: 1 }, { opacity: 0 }], options);
  sheet.animate(away, options).finished.then(gone, gone);
}

/** Something has just come into the page: runs how it comes. It is there, and takes clicks, at once. */
export function come(element: Element, move: Move | null, delay = 0): Animation | null {
  if (!move) return null;
  const { frames, ms } = framesOf(move);
  if (ms === 0) return null;
  return element.animate(frames, { duration: ms, delay: delay + (move.delay ?? 0), fill: 'backwards' });
}

/** As `come`, for a component's `use:`. */
export function comes(element: Element, move: Move | null) {
  come(element, move);
}

/**
 * One thing after another in the same place (the next song's artwork, its names): how the new one comes and
 * the last one goes, for the `use:` and the `out:` of each. The first is simply there. `way`: 1 when the new
 * one comes as the plan has it, -1 from the other side.
 */
export function turns(change: (plan: Plan) => Change, way: () => number = () => 1) {
  let first = true;
  return {
    enters(element: Element) {
      if (!first) come(element, facing(change(plan()).comes, way()));
      first = false;
    },
    goes(element: Element): TransitionConfig {
      return leaving(element, facing(change(plan()).goes, way()));
    },
  };
}

/** One of a few in a row (the notices), for Svelte's `animate:`: it glides to its new place as another goes. */
export function glidesTo(_: Element, { from, to }: { from: DOMRect; to: DOMRect }): AnimationConfig {
  const pace = plan().rows.glide;
  const [x, y] = [from.x - to.x, from.y - to.y];
  if (!pace || (Math.abs(x) < 1 && Math.abs(y) < 1)) return { duration: 0 };
  return { duration: pace.ms, easing: pace.at, css: (_t, left) => `translate:${x * left}px ${y * left}px` };
}

/** What goes is nobody's any more: Svelte makes it inert, and this hides it from screen readers as long (an `{#if}`
 *  that holds again before it has gone gives it back: ./anew.svelte.ts). */
function givenUp(element: Element) {
  element.setAttribute('aria-hidden', 'true');
  const back = new MutationObserver(() => {
    if (element.hasAttribute('inert')) return;
    element.removeAttribute('aria-hidden');
    back.disconnect();
  });
  back.observe(element, { attributes: true, attributeFilter: ['inert'] });
}

/** How something goes, for Svelte to keep it in the page until it has (`out:`): from where it is drawn now, also
 *  in the middle of coming. */
export function leaving(element: Element, move: Move | null): TransitionConfig {
  const { pace, fade } = move ?? {};
  const ms = Math.max(pace?.ms ?? 0, fade?.ms ?? 0);
  if (!move || ms === 0) return { duration: 0 };
  givenUp(element);
  const now = drawnAt(getComputedStyle(element));
  const far = { x: move.x ?? 0, y: move.y ?? 0, scale: move.scale ?? 1 };
  const between = (a: number, b: number, t: number) => +(a + (b - a) * t).toFixed(3);
  return {
    duration: ms,
    css: (_, gone) => {
      const travelled = pace ? pace.at(Math.min(1, (gone * ms) / pace.ms)) : 0;
      const faded = fade ? fade.at(Math.min(1, (gone * ms) / fade.ms)) : 0;
      return (
        `translate:${between(now.x, far.x, travelled)}px ${between(now.y, far.y, travelled)}px;` +
        `scale:${between(now.scale, far.scale, travelled)};opacity:${between(now.opacity, 0, faded)}`
      );
    },
  };
}

/** Where something is laid out, in what it is positioned in. */
export interface Place {
  top: number;
  left: number;
  width: number;
  height: number;
}

export function placeOf({ offsetTop, offsetLeft, offsetWidth, offsetHeight }: HTMLElement): Place {
  return { top: offsetTop, left: offsetLeft, width: offsetWidth, height: offsetHeight };
}

/**
 * Takes something that goes (`leaving`) out of the flow, where it is laid out (or `was`, before what stands
 * over it changed too), and cuts it at the lower edge of what scrolls it: what comes in its place has the layout
 * to itself, and nothing grows for what fades. What holds both is the one they are positioned in.
 */
export function setAside(element: HTMLElement, scroller: Element | null, was: Place = placeOf(element)) {
  const visible = scroller ? scroller.getBoundingClientRect().bottom - element.getBoundingClientRect().top : was.height;
  Object.assign(element.style, {
    position: 'absolute',
    top: `${was.top}px`,
    left: `${was.left}px`,
    width: `${was.width}px`,
    height: `${Math.max(0, Math.min(was.height, visible))}px`,
    margin: '0',
    overflow: 'visible clip',
  });
}

/** Things that come one after another: `move` on each, `step` ms after the one before it. */
export function comeOneByOne(elements: Iterable<Element>, move: Move, step: number) {
  let delay = 0;
  for (const element of elements) {
    come(element, move, delay);
    delay += step;
  }
}

/** The button pressed last: what changes in it then answers the person. */
let button: Element | null = null;

/** Notes the button of a click, before anything acts on it (App.svelte, for the whole page). */
export function notePress(event: Event) {
  // (The mini player's window has an `Element` of its own.)
  button = (event.target as Partial<Element> | null)?.closest?.('button, label, input') ?? null;
}

/** Whether `element` is in the button that was pressed last. */
export function pressed(element: Element): boolean {
  return button?.contains(element) ?? false;
}

/** How much of a pop's time its way up takes; the spring brings it back in the rest. */
const POP_TOP = 0.25;

/** A shape that has just been given (a heart, a tick) grows and springs back; where one was taken away, what is
 *  left shrinks first. */
export function pop(element: Element | null | undefined, given: boolean, pseudoElement?: string) {
  const { given: grown, taken, pace } = plan().pop;
  if (!element || !pace) return;
  element.animate(
    [{ scale: '1', easing: token('motion-ease-fluid') }, { scale: String(given ? grown : taken), offset: POP_TOP, easing: pace.css }, { scale: '1' }],
    { duration: pace.ms / (1 - POP_TOP), pseudoElement },
  );
}
