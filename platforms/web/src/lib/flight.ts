// Covers that fly (ADR-0056; docs/ui.md, "Movement"): from a card into the page it opens, and back to the card;
// from the player into Now Playing, and back. The page that opens is there at once, with its own artwork in
// its place; over both lies a copy of the cover that flies there by transforms, and the artwork under it shows
// when it has landed. So a flight holds nothing up, and can be turned round on its way: the next one takes the
// copy from where it is.
//
// The copy is a child of its layer: the column that scrolls for the pages, so that it scrolls with them and
// fades out above the player as they do, and a layer over everything for Now Playing.

import { type Pace, plan } from './motion';
import type { Box } from './tracks';

/** What flies, as it stood where it started. */
export interface Departure {
  /** Where it was drawn, in the window. */
  from: Box;
  /** The cover there, which hides; it shows again when nothing flies. */
  cover: HTMLElement;
  picture: HTMLElement;
  /** Its corners there. */
  corner: string;
}

interface Flight {
  copy: HTMLElement;
  /** Where it took off: in the page still where it comes back before it has gone. */
  from: HTMLElement;
  /** What shows once it has landed. */
  to: HTMLElement;
  over: Animation;
}

let flying: Flight | null = null;

function boxOf(element: Element): Box {
  const { x, y, width, height } = element.getBoundingClientRect();
  return { x, y, width, height };
}

/** The picture in a cover: an `Art`, or an image of its own. */
function pictureIn(cover: HTMLElement): HTMLElement {
  return cover.querySelector<HTMLElement>('.art') ?? cover;
}

/** The flight on its way is over: what it was for shows. */
function land(flight: Flight) {
  flight.from.style.visibility = '';
  flight.to.style.visibility = '';
  flight.copy.remove();
  if (flying === flight) flying = null;
}

/**
 * `cover` is about to go from the page, and flies: notes where it is drawn, or the copy that is still on its
 * way to it, and hides it. Null where covers do not fly (`plan`), or this one cannot be seen.
 */
export function takeOff(cover: HTMLElement | null): Departure | null {
  const onWay = flying;
  if (!cover || !plan().flight) {
    if (onWay) land(onWay);
    return null;
  }
  const picture = pictureIn(cover);
  const from = boxOf(onWay?.to === cover ? onWay.copy : picture);
  if (onWay) land(onWay);
  if (from.width === 0 || !inWindow(from)) return null;
  const corner = getComputedStyle(picture).borderTopLeftRadius;
  const departure = { from, cover, picture: copyOf(picture), corner };
  cover.style.visibility = 'hidden';
  return departure;
}

/** Whether a cover's middle is in the window. */
function inWindow({ x, y, width, height }: Box): boolean {
  const [cx, cy] = [x + width / 2, y + height / 2];
  return cx >= 0 && cy >= 0 && cx <= innerWidth && cy <= innerHeight;
}

/** The picture again, drawn in the first frame: its image is loaded, and is not to wait for one. */
function copyOf(picture: HTMLElement): HTMLElement {
  const copy = picture.cloneNode(true) as HTMLElement;
  for (const image of copy instanceof HTMLImageElement ? [copy] : copy.querySelectorAll('img')) {
    image.loading = 'eager';
    image.decoding = 'sync';
    image.alt = '';
  }
  copy.removeAttribute('id');
  copy.style.cssText += ';position:absolute;inset:0;width:100%;height:100%;margin:0;scale:none;translate:none;transition:none;visibility:visible';
  return copy;
}

/**
 * Lands what took off on `cover`, which has just come into the page, over `layer`. Without a place to land, or
 * with one out of sight, nothing flies: false.
 */
export function landOn(departure: Departure | null, cover: HTMLElement | null, layer: HTMLElement | null): boolean {
  const pace = plan().flight;
  const picture = cover ? pictureIn(cover) : null;
  const to = picture ? boxOf(picture) : null;
  if (!departure || !cover || !picture || !to || !layer || !pace || to.width === 0 || !inWindow(to)) {
    if (departure) departure.cover.style.visibility = '';
    return false;
  }
  fly(departure, cover, picture, to, layer, pace);
  return true;
}

function fly({ from, cover: left, picture, corner }: Departure, cover: HTMLElement, target: HTMLElement, to: Box, layer: HTMLElement, pace: Pace) {
  const origin = layer.getBoundingClientRect();
  const copy = document.createElement('div');
  copy.className = 'flight';
  copy.setAttribute('aria-hidden', 'true');
  copy.inert = true;
  const lands = getComputedStyle(target).borderTopLeftRadius;
  Object.assign(copy.style, {
    left: `${to.x - origin.x + layer.scrollLeft}px`,
    top: `${to.y - origin.y + layer.scrollTop}px`,
    width: `${to.width}px`,
    height: `${to.height}px`,
    borderRadius: lands,
  });
  const scale = from.width / to.width;
  // Its corners where it starts, for the size it has there.
  const starts = corner.endsWith('%') ? corner : `${Number.parseFloat(corner) / scale}px`;
  picture.style.borderRadius = starts;
  const other = copyOf(target);
  const same = Math.abs(Number.parseFloat(corner) - Number.parseFloat(lands) * scale) < 4 && !corner.endsWith('%');
  const fade = plan().rest?.fade;
  if (same || !fade) {
    picture.style.borderRadius = lands;
    copy.append(picture);
  } else {
    // Another shape there (the player's round cover): it comes over the first, which then goes.
    copy.append(other, picture);
    other.animate([{ opacity: 0 }, { opacity: 1 }], { duration: fade.ms, easing: fade.css });
    picture.animate([{ opacity: 1 }, { opacity: 0 }], { duration: fade.ms, delay: fade.ms, easing: fade.css, fill: 'both' });
  }
  layer.append(copy);
  cover.style.visibility = 'hidden';
  const move = `translate(${from.x - to.x}px, ${from.y - to.y}px) scale(${scale}, ${from.height / to.height})`;
  const over = copy.animate([{ transform: move }, { transform: 'none' }], { duration: pace.ms, easing: pace.css });
  const flight: Flight = { copy, from: left, to: cover, over };
  flying = flight;
  // Ended by the next flight, it has landed already.
  over.finished.then(() => land(flight), () => undefined);
}

/** Another page shows, which the cover on its way has nothing to do with: it has landed. */
export function endFlight() {
  if (flying) land(flying);
}
