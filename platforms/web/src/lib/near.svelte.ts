// What of a long list is drawn (docs/web.md, "Long lists"): the cells near the screen, with room above and below them
// for the others, which are all as high. So a list of any length costs what a screenful does, its page is as high from
// the first frame as it will be, and scrolling draws a row or two a frame. A list of rows has one cell beside another,
// a grid of covers as many as fit.

import { untrack } from 'svelte';
import { scrollerOf } from './rows';

/** A list whose parts are read where they are looked at: an array, or a list the core gives in parts (./pages.ts). */
export interface Listing<T> {
  readonly length: number;
  slice(start: number, end: number): T[];
}

/** A list of up to this many cells is drawn whole: the browser's own search finds all of it. */
const WHOLE = 60;

/** Which of `count` cells are near what shows: `from` and `to` are its edges, px below the list's first row; each row
 *  of `columns` cells is `pitch` px below the one above it, and `beyond` rows are drawn past each edge. One row is
 *  always drawn, from which the others' height is known. */
export function nearOf(view: { from: number; to: number }, of: { count: number; pitch: number; columns: number; beyond: number }): { start: number; end: number } {
  if (of.count <= WHOLE) return { start: 0, end: of.count };
  const rows = Math.ceil(of.count / of.columns);
  const first = Math.min(Math.max(0, Math.floor(view.from / of.pitch) - of.beyond), Math.max(0, rows - 1));
  const last = Math.min(rows, Math.max(first + 1, Math.ceil(view.to / of.pitch) + of.beyond));
  return { start: first * of.columns, end: Math.min(of.count, last * of.columns) };
}

/** What each kind of list was last like: one that shows again has its height, and its rows, in its first frame. */
const known = new Map<string, { pitch: number; gap: number; columns: number }>();

/** The lists in the page. */
const lists = new Set<Near>();

/** When one was scrolled last, and how long after that it still counts as scrolling (ms). */
let scrolledAt = Number.NEGATIVE_INFINITY;
const STILL_AFTER = 150;

/** Whether a list is being scrolled: nothing in it moves of its own meanwhile (docs/ui.md, "Movement"). */
export function scrolling(): boolean {
  return performance.now() - scrolledAt < STILL_AFTER;
}

/** The page was scrolled to a place of its own (Back): its lists draw what lies there before the next frame. */
export function placeLists() {
  for (const list of lists) list.place();
}

interface Options {
  /** What is known of one is known of the others of its kind. */
  kind: string;
  /** From one row to the next (px), before any was measured. */
  guess: number;
  /** Rows drawn beyond each edge of the screen: once fewer than the first are, more are drawn, up to the second. To
   *  draw several at once costs the browser little more than one, so a list that scrolls is drawn now and then. */
  beyond: readonly [least: number, most: number];
  count: () => number;
  /** What holds the cells; what is hidden from screen readers in it is no cell. */
  list: () => HTMLElement | undefined;
}

/** For one list, made with its component. */
export class Near {
  /** The first cell drawn, and the first one after it that is not. */
  start = $state(0);
  end = $state(0);
  private pitch = $state(0);
  private gap = $state(0);
  private columns = $state(1);
  private scroller: HTMLElement | null = null;
  private frame = 0;
  /** The room over the first row in the list (px). */
  private inset = 0;

  constructor(private readonly of: Options) {
    ({ pitch: this.pitch, gap: this.gap, columns: this.columns } = known.get(of.kind) ?? { pitch: of.guess, gap: 0, columns: 1 });
    const screen = typeof innerHeight === 'undefined' ? 0 : innerHeight;
    this.end = untrack(() => nearOf({ from: 0, to: screen }, this.measures(of.beyond[1])).end);
    $effect(() => {
      const list = of.list();
      if (!list) return;
      const scroller = (this.scroller = scrollerOf(list));
      const scrolled = () => {
        scrolledAt = performance.now();
        this.soon();
      };
      // Another width, larger text, or something above the list that came or went.
      const resized = new ResizeObserver(() => this.learn());
      let page: HTMLElement = list;
      while (page.parentElement && page.parentElement !== scroller) page = page.parentElement;
      for (const element of new Set([scroller, page, list])) resized.observe(element);
      scroller.addEventListener('scroll', scrolled, { passive: true });
      lists.add(this);
      untrack(() => this.learn());
      return () => {
        this.scroller = null;
        lists.delete(this);
        scroller.removeEventListener('scroll', scrolled);
        resized.disconnect();
        cancelAnimationFrame(this.frame);
        this.frame = 0;
      };
    });
    // The list grew or shrank.
    $effect(() => {
      void of.count();
      untrack(() => this.place());
    });
  }

  private measures(beyond: number) {
    const { pitch, columns } = this;
    return { count: this.of.count(), pitch, columns, beyond };
  }

  /** From one row to the next (px). */
  get rowHeight(): number {
    return this.pitch;
  }

  /** The room of the rows above those drawn, and of the ones below (px); 0: none. */
  get above(): number {
    return this.room(this.start / this.columns);
  }
  get below(): number {
    return this.room(Math.ceil((this.of.count() - this.end) / this.columns));
  }
  private room(rows: number): number {
    return rows > 0 ? rows * this.pitch - this.gap : 0;
  }

  /** Measures a row, and how many cells it has. */
  private learn() {
    const list = this.of.list();
    const cell = list?.querySelector(':scope > :not([aria-hidden])');
    if (!list || !cell) return;
    const style = getComputedStyle(list);
    this.inset = Number.parseFloat(style.paddingTop) || 0;
    // (As it is laid out: one that comes in is drawn elsewhere, and smaller.)
    const height = Number.parseFloat(getComputedStyle(cell).height);
    if (height > 0) {
      this.gap = Number.parseFloat(style.rowGap) || 0;
      this.pitch = height + this.gap;
      this.columns = style.display === 'grid' ? style.gridTemplateColumns.split(' ').length : 1;
      known.set(this.of.kind, { pitch: this.pitch, gap: this.gap, columns: this.columns });
    }
    this.place();
  }

  /** Before the next frame is drawn. */
  private soon() {
    this.frame ||= requestAnimationFrame(() => {
      this.frame = 0;
      this.place();
    });
  }

  /** Finds which cells are near the screen, and draws them when some are missing. */
  place() {
    const list = this.of.list();
    if (!list) return;
    const view = (this.scroller ?? scrollerOf(list)).getBoundingClientRect();
    const top = list.getBoundingClientRect().top + this.inset;
    const shows = { from: view.top - top, to: view.bottom - top };
    const [least, most] = this.of.beyond;
    const needed = nearOf(shows, this.measures(least));
    if (needed.start >= this.start && needed.end <= this.end && this.end <= this.of.count()) return;
    // Far from all that is drawn, as the scroll bar goes: only what shows, and the rest once it stays.
    const far = needed.start >= this.end || needed.end <= this.start;
    ({ start: this.start, end: this.end } = nearOf(shows, this.measures(far ? 1 : most)));
    if (far) this.soon();
  }
}
