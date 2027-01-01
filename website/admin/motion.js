// How the control panel moves (ADR-0056, docs/ui.md "Movement"): the Lively column, on springs, and short
// fades where the system asks for less movement. Everything here is opacity and transforms, on elements
// that are already where they belong: the new view is there and takes clicks and keys from its first
// frame, and what leaves is a picture of itself that takes none. Nothing waits for a movement.
//
// The pages are drawn anew whenever something changes (ui.js, draw). What moves has a name in `data-move`
// that stays the same from one drawing to the next, so that it can go from where it was to where it is:
//
//   row:…      a row, a card or a step: glides to its new place, fades in, fades out
//   mark:…     the mark of a choice (the page, a tab, a switch's knob): glides
//   bar:…      a bar or a column: runs to its new length from its `data-from` side
//   run:…      a number (`data-to`): runs to its new value
//   pop:…      a sign that says something is done (`data-is`): springs up when that changes
//   part:…     a section that a tab chooses (`data-is`: its place among them): comes from its side
//
// View transitions are not used: a view that is being captured takes no clicks until it has settled.

/** The values of the token group `movement`, and of `motion` where Lively has them from there. */
export const MOVE = {
  standard: { response: 340, bounce: 0.16, settles: 473 },
  snappy: { response: 260, bounce: 0.34, settles: 430 },
  fade: 140,
  fadeOut: 90,
  run: 240,
  less: 120,
  pageRise: 24,
  sectionShift: 32,
  cascadeStep: 24,
  cascadeRows: 14,
  cascadeRise: 16,
  cascadeScale: 0.97,
  popScale: 1.3,
  sheetScale: 0.92,
  sheetGone: 0.96,
  sheetRise: 16,
  noticeShift: 24,
};

const EXIT = 'cubic-bezier(0.4, 0, 1, 1)';
const FLUID = 'cubic-bezier(0.22, 1, 0.36, 1)';

/** Where a spring is at `ms`, from 0 to 1 and a little over: mass 1, stiffness (2π / response)², damping
 * ratio 1 − bounce (tests/contract/movement.json has it at every 20 ms). */
export function springAt({ response, bounce }, ms) {
  const ratio = 1 - bounce;
  const turn = (2 * Math.PI) / response;
  const swing = turn * Math.sqrt(1 - ratio * ratio);
  return 1 - Math.exp(-ratio * turn * ms) * (Math.cos(swing * ms) + ((ratio * turn) / swing) * Math.sin(swing * ms));
}

/** A spring as a curve that CSS and Web Animations take, over the time it needs to settle. */
export function curve(spring) {
  const steps = Math.ceil(spring.settles / 15);
  const at = (i) => (i === steps ? 1 : Number(springAt(spring, (spring.settles * i) / steps).toFixed(4)));
  return `linear(${Array.from({ length: steps + 1 }, (_, i) => at(i)).join(', ')})`;
}

const known = globalThis.CSS?.supports?.('transition-timing-function', 'linear(0, 1)') ?? true;
const timing = (spring) => (known ? { duration: spring.settles, easing: curve(spring) } : { duration: MOVE.run, easing: FLUID });
const STANDARD = timing(MOVE.standard);
const SNAPPY = timing(MOVE.snappy);

const less = globalThis.matchMedia?.('(prefers-reduced-motion: reduce)');
/** Whether things may travel; else they only fade. Nothing moves where nobody sees it. */
export const moves = () => !less?.matches && document.visibilityState === 'visible';

/** Gives the stylesheet the same springs, for what moves by itself under a finger. */
export function startMoving() {
  const { style } = document.documentElement;
  style.setProperty('--spring', STANDARD.easing);
  style.setProperty('--spring-ms', `${STANDARD.duration}ms`);
  style.setProperty('--snappy', SNAPPY.easing);
  style.setProperty('--snappy-ms', `${SNAPPY.duration}ms`);
}

const play = (node, from, to, options) => node.animate([from, to], { fill: 'backwards', ...options });
const fadeIn = (node, { from = 0, delay = 0 } = {}) => play(node, { opacity: from }, { opacity: 1 }, { duration: moves() ? MOVE.fade : MOVE.less, delay, easing: 'linear' });
const come = (node, transform, { spring = STANDARD, delay = 0 } = {}) => play(node, { transform }, { transform: 'none' }, { ...spring, delay });

// ---- what leaves ---------------------------------------------------------------------------------

/** Where the pictures of what left are, over the page and out of everybody's way. */
function layer() {
  let box = document.getElementById('leaving');
  if (!box) {
    box = document.createElement('div');
    box.id = 'leaving';
    box.inert = true;
    box.setAttribute('aria-hidden', 'true');
    document.body.append(box);
  }
  return box;
}

/**
 * Lets `node`, which is out of the page by now, fade away where it stood (`rect`), going to `to` as it does.
 * It keeps no id and no name: what is asked for by them is the page's. `around`: what it needs around it to
 * look the same (a row its table).
 */
function goAway(node, rect, { to = 'none', from = 'none', opacity = 1, around = null } = {}) {
  const box = document.createElement('div');
  box.className = 'left';
  Object.assign(box.style, { top: `${rect.top}px`, left: `${rect.left}px`, width: `${rect.width}px` });
  box.append(around ? around(node) : node);
  for (const named of box.querySelectorAll('[id], [data-move], [name]')) for (const name of ['id', 'data-move', 'name']) named.removeAttribute(name);
  for (const animation of node.getAnimations?.({ subtree: true }) ?? []) animation.cancel();
  layer().append(box);
  const gone = box.animate([{ opacity, transform: from }, { opacity: 0, transform: to }], { duration: MOVE.fadeOut, easing: EXIT, fill: 'forwards' });
  gone.finished.then(
    () => box.remove(),
    () => box.remove(),
  );
}

/** How a node that moves looks at this moment. */
function looks(node) {
  const { transform, opacity } = getComputedStyle(node);
  return { from: transform, opacity: Number(opacity) };
}

// ---- pages ---------------------------------------------------------------------------------------

/**
 * Shows another page in `box`: `show(view)` draws it into a view of its own, which comes from below (`way`
 * 1: its place is further down the list, or it was opened from this page), from above (-1), or is simply
 * there (0). The page before it fades out where it stood.
 */
export function turnPage(box, way, show) {
  const old = box.querySelector(':scope > .view');
  const view = document.createElement('div');
  view.className = 'view';
  const rect = old?.getBoundingClientRect();
  const look = old && moves() && way ? looks(old) : null;
  box.replaceChildren(view);
  if (look) goAway(old, rect, { from: look.from, to: look.from, opacity: look.opacity });
  show(view);
  if (!way) return;
  fadeIn(view);
  if (moves()) come(view, `translateY(${way * MOVE.pageRise}px)`);
}

// ---- what changes on a page ----------------------------------------------------------------------

/** The lists and charts that were shown already: they come in the first time only, not when they are gone
 * back to or asked for again. */
const seen = new Set();

const inSight = ({ top, bottom }) => bottom > 0 && top < innerHeight;

/** Where a node stands in what holds it: a card that moves takes its rows along, which then stay. */
function place(node, rect) {
  const holder = node.parentElement?.closest('[data-move]')?.getBoundingClientRect() ?? { left: 0, top: 0 };
  return { left: rect.left - holder.left, top: rect.top - holder.top };
}

/** Everything with a name in `box`, with where it is and what it says now; and, while it still moves, how
 * far it has to go (`on`) and how much of it is seen. */
function measure(box) {
  const found = new Map();
  for (const node of box.querySelectorAll('[data-move]')) {
    const rect = node.getBoundingClientRect();
    const running = node.getAnimations().filter((animation) => animation.playState === 'running');
    let on = null;
    if (running.length) {
      const { transform, opacity } = getComputedStyle(node);
      const { m41, m42 } = new DOMMatrixReadOnly(transform);
      on = { x: m41, y: m42, opacity: Number(opacity) };
    }
    found.set(node.dataset.move, { node, rect, at: place(node, rect), running, on, is: node.dataset.is ?? null, to: node.dataset.to ?? null });
  }
  return found;
}

/** Goes on with the movements `before` had, on the element that took its place. */
function goOn(node, running) {
  for (const animation of running) {
    const { effect } = animation;
    const next = new Animation(new KeyframeEffect(node, effect.getKeyframes(), effect.getTiming()));
    next.currentTime = animation.currentTime;
    next.play();
  }
}

/** A row that left: its own table around it, with its cells as wide as they were. */
function asTable(row) {
  const table = document.createElement('table');
  table.className = row.dataset.table ?? 'table';
  const body = document.createElement('tbody');
  body.append(row);
  table.append(body);
  return table;
}

function row(node, before, kept) {
  const rect = node.getBoundingClientRect();
  const at = place(node, rect);
  if (!before) {
    // A new one among those that were there.
    if (kept && inSight(rect)) {
      fadeIn(node);
      come(node, `scale(${MOVE.cascadeScale})`);
    }
    return;
  }
  const on = before.on ?? { x: 0, y: 0, opacity: 1 };
  const [dx, dy] = [before.at.left - on.x - at.left, before.at.top - on.y - at.top];
  if (Math.abs(dx) < 1 && Math.abs(dy) < 1) {
    if (before.on) goOn(node, before.running);
  } else if (inSight(rect) || inSight(before.rect)) {
    come(node, `translate(${dx + on.x}px, ${dy + on.y}px)`);
    if (on.opacity < 1) fadeIn(node, { from: on.opacity });
  }
}

function mark(node, before) {
  if (!before) return;
  const rect = node.getBoundingClientRect();
  if (!rect.width || !before.rect.width) return;
  const at = place(node, rect);
  const [dx, dy, scale] = [before.at.left - at.left, before.at.top - at.top, before.rect.width / rect.width];
  if (Math.abs(dx) < 1 && Math.abs(dy) < 1) return;
  come(node, `translate(${dx}px, ${dy}px) scaleX(${scale})`, { spring: node.dataset.spring === 'snappy' ? SNAPPY : STANDARD });
}

/** `kept`: others of its chart were there, or the chart is shown the first time; else it is simply there. */
function bar(node, before, kept) {
  const across = node.dataset.from === 'left';
  const rect = node.getBoundingClientRect();
  const size = across ? rect.width : rect.height;
  if (!size || !inSight(rect) || (!before && !kept)) return;
  const was = before ? (across ? before.rect.width : before.rect.height) : 0;
  if (Math.abs(was - size) < 0.5) return;
  play(node, { transform: `scale${across ? 'X' : 'Y'}(${was / size})` }, { transform: 'none' }, { duration: MOVE.run, easing: FLUID });
}

/** Runs a number to its new value, as it is written (`data-as`: with a comma for the thousands). */
function run(node, before) {
  const [from, to] = [Number(before?.to ?? NaN), Number(node.dataset.to)];
  const text = [...node.childNodes].find((child) => child.nodeType === Node.TEXT_NODE);
  if (!text || !Number.isFinite(from) || !Number.isFinite(to) || from === to) return;
  const last = text.data;
  const started = performance.now();
  const say = new Intl.NumberFormat('en-GB');
  const step = (now) => {
    const part = Math.min(1, Math.max(0, (now - started) / MOVE.run));
    // Something else may have been written there since.
    if (!node.isConnected) return;
    text.data = part === 1 ? last : say.format(Math.round(from + (to - from) * (1 - (1 - part) ** 3)));
    if (part < 1) requestAnimationFrame(step);
  };
  text.data = say.format(from);
  requestAnimationFrame(step);
}

function pop(node, before) {
  if (!before || before.is === node.dataset.is) return;
  come(node, `scale(${node.dataset.scale ?? MOVE.popScale})`, { spring: SNAPPY });
}

/** A section comes from the side its tab is on, and the one before it goes the other way. */
function part(node, before) {
  if (!before || before.is === node.dataset.is) return;
  const way = Math.sign(Number(node.dataset.is) - Number(before.is)) || 1;
  fadeIn(node);
  come(node, `translateX(${way * MOVE.sectionShift}px)`);
  if (inSight(before.rect)) goAway(before.node, before.rect, { to: `translateX(${(-way * MOVE.sectionShift) / 2}px)` });
}

const KINDS = { row, mark, bar, run, pop, part };

/**
 * Makes a change to `box` (`change`) and moves what has a name from where it was to where it is now. `next`
 * are the elements it will hold, when they are known: the rows that won't be among them fade out.
 */
export function moving(box, change, next = null) {
  if (!moves() || !box.isConnected) {
    const was = box.isConnected ? new Map([...box.querySelectorAll('[data-move^="part:"]')].map((node) => [node.dataset.move, node.dataset.is])) : new Map();
    change();
    // Less movement: a section that changes fades in, and the rest is where it is.
    for (const node of box.querySelectorAll('[data-move^="part:"]')) if (was.has(node.dataset.move) && was.get(node.dataset.move) !== node.dataset.is) fadeIn(node);
    return;
  }
  const before = measure(box);
  const waited = !!box.querySelector('.bones');
  const stays = next && new Set(next.flatMap((node) => (node.querySelectorAll ? [node, ...node.querySelectorAll('[data-move^="row:"]')] : [])).map((node) => node.dataset?.move));
  const leaving = [];
  if (stays) {
    for (const [name, was] of before) {
      if (!name.startsWith('row:') || stays.has(name) || !inSight(was.rect) || leaving.length >= MOVE.cascadeRows) continue;
      // Its cells keep the widths the table gave them.
      for (const cell of was.node.cells ?? []) cell.style.width = `${cell.getBoundingClientRect().width}px`;
      leaving.push(was);
    }
  }
  change();
  const group = (name) => name.split('/')[0];
  const fresh = new Set([...box.querySelectorAll('[data-list]')].filter((list) => !seen.has(list.dataset.list)));
  const there = new Set([...before.keys()].map(group));
  const charts = new Set();
  // What a section brings along comes with it, and doesn't move in it too.
  const sections = [...box.querySelectorAll('[data-move^="part:"]')].filter((node) => before.has(node.dataset.move) && before.get(node.dataset.move).is !== node.dataset.is);
  for (const node of box.querySelectorAll('[data-move]')) {
    const name = node.dataset.move;
    const kind = name.split(':')[0];
    const list = node.closest('[data-list]');
    if ((kind === 'row' && list && fresh.has(list)) || sections.some((section) => section !== node && section.contains(node))) continue;
    const first = kind === 'bar' && !seen.has(group(name));
    if (first) charts.add(group(name));
    KINDS[kind](node, before.get(name) ?? null, first || there.has(group(name)));
  }
  for (const chart of charts) seen.add(chart);
  for (const list of fresh) {
    if (sections.some((section) => section.contains(list))) seen.add(list.dataset.list);
    else comeIn(list);
  }
  for (const was of leaving) if (!was.node.isConnected) goAway(was.node, was.rect, { around: was.node.cells ? asTable : null });
  // What was being loaded takes the place of its bones.
  if (waited && !box.querySelector('.bones')) for (const answer of box.querySelectorAll('.answer')) if (!answer.querySelector('[data-list]')) fadeIn(answer);
}

/** A list shown the first time: its first rows one after another, the rest with the last of them. */
function comeIn(list) {
  seen.add(list.dataset.list);
  const rows = [...list.querySelectorAll('[data-move^="row:"]')].filter((node) => node.closest('[data-list]') === list && inSight(node.getBoundingClientRect()));
  const small = list.dataset.as === 'cards' ? ` scale(${MOVE.cascadeScale})` : '';
  rows.forEach((node, i) => {
    const delay = Math.min(i, MOVE.cascadeRows - 1) * MOVE.cascadeStep;
    fadeIn(node, { delay });
    come(node, `translateY(${MOVE.cascadeRise}px)${small}`, { delay });
  });
}

// ---- dialogs and the message -----------------------------------------------------------------------

/** On a phone a dialog stands at the lower edge and comes from there. */
const atTheEdge = () => matchMedia('(max-width: 720px)').matches;

/** A dialog that has just opened: from a little smaller and lower, or from the lower edge. */
export function rise(sheet) {
  fadeIn(sheet);
  if (moves()) come(sheet, atTheEdge() ? 'translateY(60%)' : `translateY(${MOVE.sheetRise}px) scale(${MOVE.sheetScale})`);
}

/** Takes a dialog away: `close()` closes it at once, and a picture of it fades where it stood. */
export function sink(sheet, close) {
  if (!moves() || !sheet.open) {
    close();
    return;
  }
  const rect = sheet.getBoundingClientRect();
  const look = looks(sheet);
  const inside = [...sheet.children];
  close();
  const picture = document.createElement('div');
  picture.className = `${sheet.className} picture`;
  picture.style.height = `${rect.height}px`;
  picture.append(...inside);
  const scrim = document.createElement('div');
  scrim.className = 'scrim';
  layer().append(scrim);
  const clear = scrim.animate([{ opacity: 1 }, { opacity: 0 }], { duration: MOVE.fadeOut, easing: 'linear', fill: 'forwards' });
  clear.finished.finally(() => scrim.remove());
  goAway(picture, rect, { from: 'none', opacity: look.opacity, to: atTheEdge() ? 'translateY(24px)' : `scale(${MOVE.sheetGone})` });
}

/** At the lower edge a dialog follows the finger that holds its title, down and out, or back on the spring
 * when it is let go too early. `close` may refuse: then it comes back too. */
export function follow(sheet, title, close) {
  let held = null;
  const by = (event) => Math.max(0, event.clientY - held.y);
  title.addEventListener('pointerdown', (event) => {
    if (event.pointerType === 'mouse' || !atTheEdge()) return;
    held = { y: event.clientY, at: event.timeStamp };
    title.setPointerCapture(event.pointerId);
  });
  title.addEventListener('pointermove', (event) => {
    if (held) sheet.style.translate = `0 ${by(event)}px`;
  });
  const letGo = (event) => {
    if (!held) return;
    const far = by(event);
    const fast = far / Math.max(1, event.timeStamp - held.at) > 0.5;
    held = null;
    if (event.type === 'pointerup' && (far > sheet.offsetHeight / 3 || (fast && far > 24)) && close()) return;
    sheet.style.translate = '';
    if (far && moves()) come(sheet, `translateY(${far}px)`);
  };
  title.addEventListener('pointerup', letGo);
  title.addEventListener('pointercancel', letGo);
}

/** The message line comes from the edge it stands at. */
export function drop(line) {
  fadeIn(line);
  if (moves()) come(line, `translateY(${atEdge(line)}px)`, { spring: SNAPPY });
}

const atEdge = (line) => (line.getBoundingClientRect().top > innerHeight / 2 ? 1 : -1) * MOVE.noticeShift;

/** And goes back there: a picture of it, since the line itself is empty at once. */
export function lift(line) {
  if (!moves() || line.hidden) return;
  const rect = line.getBoundingClientRect();
  const picture = line.cloneNode(true);
  picture.removeAttribute('id');
  picture.classList.add('picture');
  for (const said of picture.querySelectorAll('[role]')) said.removeAttribute('role');
  goAway(picture, rect, { to: `translateY(${atEdge(line)}px)` });
}

/** A sign that something worked: it springs up in its place. */
export function springUp(node) {
  if (moves()) come(node, `scale(${MOVE.popScale})`, { spring: SNAPPY });
}

/** What was folded and is open now: it comes from just above. */
export function unfold(node) {
  fadeIn(node);
  if (moves()) come(node, 'translateY(-12px)');
}
