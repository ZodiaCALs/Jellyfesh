// Lists that move (ADR-0056; docs/ui.md, "Movement"): their first rows and covers come in one after another the
// first time they show, and when rows are added, removed, sorted or moved, the others glide to their new places,
// a new one comes and a removed one goes. Only what is in view moves, over a layout that is already the new one,
// and nothing here runs while a list scrolls.

import { come, comeOneByOne, type Move, plan } from './motion';

/** What scrolls an element: its nearest ancestor that does. */
export function scrollerOf(element: HTMLElement): HTMLElement {
  for (let node = element.parentElement; node; node = node.parentElement) {
    const overflow = getComputedStyle(node).overflowY;
    if (overflow === 'auto' || overflow === 'scroll') return node;
  }
  return document.scrollingElement as HTMLElement;
}

/** A key for each of `ids` that stays with it wherever it stands; one that is there again counts on. */
export function keysOf(ids: string[]): string[] {
  const seen = new Map<string, number>();
  return ids.map((id) => {
    const nth = (seen.get(id) ?? 0) + 1;
    seen.set(id, nth);
    return nth === 1 ? id : `${id}\u001f${nth}`;
  });
}

/** Whether `next` is `last`, or `last` with more at its end (the next page of a list). */
export function goesOn(last: readonly unknown[], next: readonly unknown[]): boolean {
  return next.length >= last.length && last.every((key, index) => key === next[index]);
}

/** The first of `count` things, in the order they lie, that `reaches` (none before it does). */
export function firstThat(count: number, reaches: (index: number) => boolean): number {
  let low = 0;
  let high = count;
  while (low < high) {
    const middle = (low + high) >>> 1;
    if (reaches(middle)) high = middle;
    else low = middle + 1;
  }
  return low;
}

/** What marks a row that is gone, while it fades (after the others in the list, and no longer one of them). */
const GOING = 'going';

/** The rows of `list` that lie between two heights of the window, found without looking at the others. What is
 *  hidden from screen readers in it is no row: the room of those a long list does not draw. */
function rowsBetween(list: Element, top: number, bottom: number): Element[] {
  const children = list.children;
  const found: Element[] = [];
  for (let i = firstThat(children.length, (index) => children[index].getBoundingClientRect().bottom > top); i < children.length; i++) {
    if (children[i].classList.contains(GOING) || children[i].getBoundingClientRect().top >= bottom) break;
    if (!children[i].hasAttribute('aria-hidden')) found.push(children[i]);
  }
  return found;
}

/** The lists whose first rows may still come in: none once the page was there before (Back), or is being read
 *  again (Refresh). */
let fresh = true;

/** Whether the lists that show from now on come in one after another. */
export function listsAreFresh(are: boolean) {
  fresh = are;
}

/**
 * On a list that has just come into the page with its first rows or covers: they come one after another, the
 * first ones of them (`plan().list`), and the others in view with the last; what lies below is simply there.
 */
export function cascade(list: HTMLElement, of: 'rows' | 'covers' | null) {
  const moves = plan().list;
  if (!moves || !fresh || !of) return;
  // (A shelf of covers goes on past the window's side.)
  const inView = rowsBetween(list, 0, innerHeight).filter((row) => row.getBoundingClientRect().left < innerWidth);
  const move: Move = of === 'covers' ? moves.cover : moves.row;
  comeOneByOne(inView.slice(0, moves.count), move, moves.step);
  for (const late of inView.slice(moves.count)) come(late, move, (moves.count - 1) * moves.step);
}

/** How high a card of a grid is (px): those below the window's edge are not laid out yet and take the room of
 *  one that is, so that a page shown again is as high from its first frame as when it was left. */
let cardHeight = 230;

/** On a grid of cards: gives it `--card-height`, and learns it from its first card. */
export function cards(grid: HTMLElement) {
  const learn = () => {
    const height = (grid.firstElementChild as HTMLElement | null)?.offsetHeight;
    if (height) cardHeight = height;
    grid.style.setProperty('--card-height', `${cardHeight}px`);
  };
  grid.style.setProperty('--card-height', `${cardHeight}px`);
  const observer = new ResizeObserver(learn);
  observer.observe(grid);
  return { destroy: () => observer.disconnect() };
}

/** Where a row was drawn. */
interface Spot {
  x: number;
  y: number;
  width: number;
  height: number;
}

/**
 * The rows of one list, by their elements (each keyed to what it shows, so that it moves with it). `before` the
 * page changes the list notes where they are drawn, `after` lets them glide from there.
 */
export class Rows {
  private drawn: Map<Element, Spot> | null = null;
  private keys: readonly unknown[] | null = null;
  private of: unknown = null;

  /** `keys`: what the list is about to show. Nothing moves for more at its end, or for the same again. */
  before(list: HTMLElement | undefined, keys: readonly unknown[]) {
    const last = this.keys;
    this.keys = keys;
    if (last && !goesOn(last, keys)) this.note(list);
  }

  /** As `before`, for a list that is read in parts (./pages.ts): another `of` is another list. */
  changed(list: HTMLElement | undefined, of: unknown) {
    const last = this.of;
    this.of = of;
    if (last && last !== of) this.note(list);
  }

  /** Notes where the rows are drawn now. */
  note(list: HTMLElement | undefined) {
    this.drawn = null;
    if (!list || !plan().rows.comes) return;
    // A screen beyond each edge too, so that what comes into view glides in from where it was.
    const near = rowsBetween(list, -innerHeight, 2 * innerHeight);
    this.drawn = new Map(near.map((row) => [row, row.getBoundingClientRect()]));
  }

  /** The list is laid out anew: every row in view comes from where it was drawn. */
  after(list: HTMLElement | undefined) {
    const drawn = this.drawn;
    this.drawn = null;
    if (!list || !drawn || drawn.size === 0) return;
    const { glide, comes, goes } = plan().rows;
    for (const row of rowsBetween(list, 0, innerHeight)) {
      const from = drawn.get(row);
      if (!from) {
        come(row, comes);
        continue;
      }
      const to = row.getBoundingClientRect();
      // About its middle, as one that was held was larger.
      const [x, y] = [from.x + from.width / 2 - to.x - to.width / 2, from.y + from.height / 2 - to.y - to.height / 2];
      if (glide && (Math.abs(x) >= 1 || Math.abs(y) >= 1)) come(row, { x, y, scale: from.width / to.width, pace: glide });
    }
    if (!goes?.fade) return;
    const origin = list.getBoundingClientRect();
    for (const [row, { x, y, width, height }] of drawn) {
      // Gone from the page: it stands where it was while it fades, and nothing counts it any more.
      if (row.isConnected || !(row instanceof HTMLElement) || y > innerHeight || y + height < 0) continue;
      row.inert = true;
      row.setAttribute('aria-hidden', 'true');
      row.classList.add(GOING);
      Object.assign(row.style, {
        left: `${x - origin.x - list.clientLeft + list.scrollLeft}px`,
        top: `${y - origin.y - list.clientTop + list.scrollTop}px`,
        width: `${width}px`,
        height: `${height}px`,
      });
      list.append(row);
      row
        .animate([{ opacity: 1 }, { opacity: 0 }], { duration: goes.fade.ms, easing: goes.fade.css, fill: 'forwards' })
        .finished.catch(() => undefined)
        .then(() => row.remove());
    }
  }
}
