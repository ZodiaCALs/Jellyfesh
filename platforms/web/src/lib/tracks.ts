// Where a few choices stand side by side or under one another: the tracks of segmented controls and tabs, and
// the lists of places (controls.css, components/Sidebar.svelte). Where a track's options do not fit, it
// scrolls sideways instead of wrapping, and the chosen option is brought into view. The mark of the choice,
// the filled capsule under it, glides there from the option chosen before (docs/ui.md, "Movement").

import { type Pace, plan } from './motion';

/** Where a track scrolls to so that the option from `left`, `width` wide, is in its middle. */
export function middleOf(track: { clientWidth: number; scrollWidth: number }, left: number, width: number): number {
  const end = Math.max(0, track.scrollWidth - track.clientWidth);
  return Math.min(end, Math.max(0, left - (track.clientWidth - width) / 2));
}

/** On a track: keeps its chosen option (`.on`) in view, also when `chosen` changes. */
export function chosenInView(track: HTMLElement, _chosen: unknown) {
  // After the page has drawn the new choice.
  const show = () =>
    queueMicrotask(() => {
      const on = track.querySelector<HTMLElement>(':scope > .on');
      if (on) track.scrollLeft = middleOf(track, on.offsetLeft, on.offsetWidth);
    });
  show();
  return { update: show };
}

/** Where a mark is: its corner, and how large it is. */
export interface Box {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** The box between `from` and `to`, `t` of the way (past 1 while a spring bounces). */
export function between(from: Box, to: Box, t: number): Box {
  const at = (a: number, b: number) => a + (b - a) * t;
  return { x: at(from.x, to.x), y: at(from.y, to.y), width: at(from.width, to.width), height: at(from.height, to.height) };
}

/** The transform that draws the box `to` as `from`, about its top left corner. */
export function asDrawn(from: Box, to: Box): string {
  const scale = `${+(from.width / to.width).toFixed(4)}, ${+(from.height / to.height).toFixed(4)}`;
  return `translate(${+(from.x - to.x).toFixed(2)}px, ${+(from.y - to.y).toFixed(2)}px) scale(${scale})`;
}

function boxOf(element: Element): Box {
  const { x, y, width, height } = element.getBoundingClientRect();
  return { x, y, width, height };
}

/** What has the mark: a track's option, or what a list of places says (controls.css). */
const CHOSEN = ':scope > .on, .marked';

/**
 * On what holds a few choices: when another one is chosen, its mark (its `::before`, which lies under every
 * option's words: controls.css) glides there from the one before, or, when it is still on its way,
 * from where it is. At rest the mark is the chosen option's own, and nothing keeps it in its place.
 */
export function glides(track: HTMLElement, _chosen: unknown) {
  let at = track.querySelector<HTMLElement>(CHOSEN);
  /** The glide on its way: where it came from, where it goes, both measured against the track. */
  let running: { animation: Animation; from: Box; to: Box } | null = null;

  /** An element's box, as the track lies and is scrolled now. */
  const within = (box: Box): Box => {
    const origin = track.getBoundingClientRect();
    return { ...box, x: box.x - origin.x + track.scrollLeft, y: box.y - origin.y + track.scrollTop };
  };

  function glide(from: Box, to: Box, next: HTMLElement, pace: Pace) {
    const animation = next.animate([{ transform: asDrawn(from, to) }, { transform: 'none' }], {
      duration: pace.ms,
      easing: pace.css,
      pseudoElement: '::before',
    });
    running = { animation, from, to };
    const over = () => {
      if (running?.animation === animation) running = null;
    };
    animation.addEventListener('finish', over);
    animation.addEventListener('cancel', over);
  }

  // After `chosenInView` has scrolled the track, still before the next frame.
  const change = () =>
    queueMicrotask(() => {
      const next = track.querySelector<HTMLElement>(CHOSEN);
      const last = at;
      if (next === last) return;
      at = next;
      const pace = plan().mark;
      const progress = running?.animation.effect?.getComputedTiming().progress;
      const midway = running && typeof progress === 'number' ? between(running.from, running.to, progress) : null;
      running?.animation.cancel();
      running = null;
      if (!next || !last?.isConnected || !pace) return;
      const to = within(boxOf(next));
      if (to.width === 0) return;
      glide(midway ?? within(boxOf(last)), to, next, pace);
    });
  return { update: change };
}
