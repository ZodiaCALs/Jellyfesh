// The control panel's building blocks: elements, icons, buttons, tables, states, dialogs and the
// message line. Every text goes in as text, never as HTML (devices say their own names), and styles
// are set from script, so the page needs neither inline styles nor inline scripts.

import { app, words } from './app.js';
import { ago, exactTime, number } from './format.js';
import { drop, follow, lift, moving, rise, sink, springUp } from './motion.js';

const SVG = 'http://www.w3.org/2000/svg';

/**
 * An element: `h('p', {class: 'hint'}, 'text', node, …)`. `on…` functions listen, `style` is an
 * object, `true` sets a bare attribute, and null or false leave one out (children too).
 */
export function h(tag, props = {}, ...children) {
  const node = document.createElement(tag);
  for (const [name, value] of Object.entries(props ?? {})) {
    if (value == null || value === false) continue;
    if (name.startsWith('on')) node.addEventListener(name.slice(2), value);
    else if (name === 'style') for (const [property, v] of Object.entries(value)) node.style.setProperty(property, v);
    else if (name === 'value') node.value = value;
    else if (name === 'checked') node.checked = value;
    else node.setAttribute(name, value === true ? '' : value);
  }
  node.append(...children.flat(Infinity).filter((child) => child != null && child !== false));
  return node;
}

/** 24 × 24 line icons, drawn for this page. */
const ICONS = {
  overview: 'M4 6a2 2 0 0 1 2-2h2.5a2 2 0 0 1 2 2v2.5a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2zM13.5 6a2 2 0 0 1 2-2H18a2 2 0 0 1 2 2v2.5a2 2 0 0 1-2 2h-2.5a2 2 0 0 1-2-2zM4 15.5a2 2 0 0 1 2-2h2.5a2 2 0 0 1 2 2V18a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2zM13.5 15.5a2 2 0 0 1 2-2H18a2 2 0 0 1 2 2V18a2 2 0 0 1-2 2h-2.5a2 2 0 0 1-2-2z',
  codes: 'M8 19.5a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM10.9 12.7 19.5 4M15.5 8l3 3',
  accounts: 'M9.5 11.5a3.6 3.6 0 1 0 0-7.2 3.6 3.6 0 0 0 0 7.2zM3 19.5a6.5 6.5 0 0 1 13 0M15.6 4.6a3.6 3.6 0 0 1 0 6.6M18.2 14a6.5 6.5 0 0 1 2.8 5.5',
  person: 'M12 11.5a3.8 3.8 0 1 0 0-7.6 3.8 3.8 0 0 0 0 7.6zM5 19.8a7 7 0 0 1 14 0',
  sessions: 'M16 16.5H3.5M5 14V6.5A1.5 1.5 0 0 1 6.5 5h10A1.5 1.5 0 0 1 18 6.5V8M17.5 11h2.5a1.5 1.5 0 0 1 1.5 1.5v5a1.5 1.5 0 0 1-1.5 1.5h-2.5a1.5 1.5 0 0 1-1.5-1.5v-5a1.5 1.5 0 0 1 1.5-1.5z',
  activity: 'M3.5 12h3.7l2.8-7 4 14 2.8-7h3.7',
  server: 'M6 4.5h12a2 2 0 0 1 2 2V9a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6.5a2 2 0 0 1 2-2zM6 13h12a2 2 0 0 1 2 2v2.5a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V15a2 2 0 0 1 2-2zM7.7 7.75h.1M7.7 16.25h.1M11.5 7.75h5M11.5 16.25h5',
  settings: 'M4 7.5h8.5M17.5 7.5H20M4 16.5h2.5M11.5 16.5H20M15 10a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5zM9 19a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5z',
  search: 'M11 17.5a6.5 6.5 0 1 0 0-13 6.5 6.5 0 0 0 0 13zM15.8 15.8l4 4',
  plus: 'M12 5v14M5 12h14',
  copy: 'M11.5 9H18a2 2 0 0 1 2 2v6.5a2 2 0 0 1-2 2h-6.5a2 2 0 0 1-2-2V11a2 2 0 0 1 2-2zM6.5 15H6a2 2 0 0 1-2-2V6.5a2 2 0 0 1 2-2h6.5a2 2 0 0 1 2 2V6.5',
  check: 'M5 12.5l4.5 4.5L19 7.5',
  verify: 'M12 20.5a8.5 8.5 0 1 0 0-17 8.5 8.5 0 0 0 0 17zM8.2 12.3l2.6 2.6 5-5.4',
  close: 'M6.5 6.5l11 11M17.5 6.5l-11 11',
  right: 'M9.5 5.5 16 12l-6.5 6.5',
  left: 'M14.5 5.5 8 12l6.5 6.5',
  macos: 'M6.5 5h11A1.5 1.5 0 0 1 19 6.5V15H5V6.5A1.5 1.5 0 0 1 6.5 5zM2.5 18.5h19',
  windows: 'M5 4.5h14a1.5 1.5 0 0 1 1.5 1.5v8.5A1.5 1.5 0 0 1 19 16H5a1.5 1.5 0 0 1-1.5-1.5V6A1.5 1.5 0 0 1 5 4.5zM8.5 20h7M12 16v4',
  linux: 'M5 4.5h14A1.5 1.5 0 0 1 20.5 6v12a1.5 1.5 0 0 1-1.5 1.5H5A1.5 1.5 0 0 1 3.5 18V6A1.5 1.5 0 0 1 5 4.5zM7.5 9l3 3-3 3M13 15h3.5',
  android: 'M9 3h6a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H9a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2zM11 18h2',
  web: 'M12 20.5a8.5 8.5 0 1 0 0-17 8.5 8.5 0 0 0 0 17zM3.5 12h17M12 3.5c2.5 2.6 3.7 5.4 3.7 8.5s-1.2 5.9-3.7 8.5c-2.5-2.6-3.7-5.4-3.7-8.5S9.5 6.1 12 3.5z',
  clock: 'M12 20.5a8.5 8.5 0 1 0 0-17 8.5 8.5 0 0 0 0 17zM12 7.5V12l3 2',
  alert: 'M12 4.5l8.7 15H3.3zM12 10v4M12 16.7v.1',
  info: 'M12 20.5a8.5 8.5 0 1 0 0-17 8.5 8.5 0 0 0 0 17zM12 11v5M12 8v.1',
  lock: 'M7.5 10.5h9A2.5 2.5 0 0 1 19 13v4.5a2.5 2.5 0 0 1-2.5 2.5h-9A2.5 2.5 0 0 1 5 17.5V13a2.5 2.5 0 0 1 2.5-2.5zM8 10.5V8a4 4 0 0 1 8 0v2.5',
  refresh: 'M19.5 12a7.5 7.5 0 1 1-2.3-5.4L19.5 9M19.5 4.5V9H15',
  out: 'M13.5 4.5h-6A2.5 2.5 0 0 0 5 7v10a2.5 2.5 0 0 0 2.5 2.5h6M16.5 8l4 4-4 4M20.5 12H10',
  link: 'M13.5 5H19v5.5M19 5l-8.5 8.5M10 6H7.5A2.5 2.5 0 0 0 5 8.5v8A2.5 2.5 0 0 0 7.5 19h8a2.5 2.5 0 0 0 2.5-2.5V14',
  eye: 'M2.7 12S6 5.7 12 5.7 21.3 12 21.3 12 18 18.3 12 18.3 2.7 12 2.7 12zM12 14.7a2.7 2.7 0 1 0 0-5.4 2.7 2.7 0 0 0 0 5.4z',
  trash: 'M5 7h14M10 7V5h4v2M7 7l.8 12h8.4L17 7',
  block: 'M12 20.5a8.5 8.5 0 1 0 0-17 8.5 8.5 0 0 0 0 17zM6.2 6.2l11.6 11.6',
  cloud: 'M7.2 18.5a4.2 4.2 0 0 1-.5-8.4 5.6 5.6 0 0 1 10.8-.6 4.5 4.5 0 0 1-.3 9z',
  nas: 'M7 3.5h10a2 2 0 0 1 2 2v13a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2v-13a2 2 0 0 1 2-2zM5 14.5h14M9 7.2v3.6M12 7.2v3.6M15 7.2v3.6M15.6 17.5h.1',
  download: 'M12 4v11M7.5 10.5 12 15l4.5-4.5M5 19.5h14',
  table: 'M6 5h12a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2zM4 10h16M10 10v9',
  chart: 'M5 19v-7M10 19V6M15 19v-5M20 19V9',
  pencil: 'M5 19l1-4L16.2 4.8l3 3L9 18z',
};

export function icon(name, className = '') {
  const svg = document.createElementNS(SVG, 'svg');
  for (const [k, v] of Object.entries({ viewBox: '0 0 24 24', class: `icon ${className}`.trim(), 'aria-hidden': 'true', focusable: 'false' })) svg.setAttribute(k, v);
  const path = document.createElementNS(SVG, 'path');
  path.setAttribute('d', ICONS[name]);
  svg.append(path);
  return svg;
}

/** The icon of a system: a laptop, a desktop, a terminal, a phone, a globe. */
export function systemIcon(platform) {
  return icon(platform in ICONS ? platform : 'windows');
}

/**
 * A button. `kind`: `primary`, `danger`, `ghost` or none; `icon`: before its label; `label`: what a
 * screen reader hears instead of its text; `id`: keeps the focus on it when the page around it is
 * drawn again.
 */
export function button(text, { kind = '', icon: name = null, label = null, id = null, title = null, disabled = false, type = 'button', onclick = null } = {}) {
  return h('button', { type, class: `btn ${kind}`.trim(), 'aria-label': label, id, title, disabled, onclick }, name && icon(name), h('span', {}, text));
}

/** A round button with only an icon, and its name for everyone else. */
export function iconButton(name, label, { id = null, kind = '', onclick = null, disabled = false } = {}) {
  return h('button', { type: 'button', class: `btn round ${kind}`.trim(), 'aria-label': label, title: label, id, onclick, disabled }, icon(name));
}

/** A link that looks like a button; to another site it opens a new tab and says so. */
export function linkButton(text, href, { kind = '', icon: name = null, id = null, outside = false, onclick = null } = {}) {
  return h(
    'a',
    { class: `btn ${kind}`.trim(), href, id, onclick, ...(outside ? { target: '_blank', rel: 'noopener noreferrer' } : {}) },
    name && icon(name),
    h('span', {}, text),
    outside && [icon('link', 'small'), h('span', { class: 'only-heard' }, ' (opens in a new tab)')],
  );
}

/** A link in a sentence, to another site. */
export function outsideLink(text, href) {
  return h('a', { href, target: '_blank', rel: 'noopener noreferrer' }, text, h('span', { class: 'only-heard' }, ' (opens in a new tab)'));
}

/** A state: a dot and a word, never the colour alone. `of`: what it is the state of, so that a change of it
 * is seen. */
export function badge(text, tone, of = null) {
  return h('span', { class: `badge ${tone}`, ...(of ? { 'data-move': `pop:state/${of}`, 'data-is': text, 'data-scale': '1.12' } : {}) }, h('span', { class: 'dot', 'aria-hidden': 'true' }), text);
}

/** How long ago `ms` was, with the whole time to hover; `tick` keeps it right. */
export function timeAgo(ms, now) {
  if (ms == null) return h('span', {}, '—');
  return h('time', { datetime: new Date(ms).toISOString(), title: exactTime(ms), 'data-ago': ms }, ago(ms, now));
}

/** Brings every "3 minutes ago" on the page up to date. */
export function tickTimes(now) {
  for (const node of document.querySelectorAll('time[data-ago]')) {
    const text = ago(Number(node.dataset.ago), now);
    if (node.textContent !== text) node.textContent = text;
  }
}

/** A card with a title, and what stands beside the title. */
export function card(title, { side = null, id = null, className = '', hint = null } = {}, ...children) {
  const name = id ? `${id}-title` : null;
  return h(
    'section',
    { class: `card ${className}`.trim(), id, 'aria-labelledby': name },
    title && h('header', { class: 'card-head' }, h('div', {}, h('h2', { id: name }, title), hint && h('p', { class: 'hint' }, hint)), side),
    ...children,
  );
}

/** A page's title, a line under it, and its actions. */
export function pageHead(title, { line = null, actions = [], back = null } = {}) {
  return h(
    'header',
    { class: `page-head${back ? ' has-back' : ''}` },
    back && h('a', { class: 'back', href: back.href }, icon('left'), back.text),
    h('div', { class: 'page-title' }, h('h1', { id: 'page-title', tabindex: '-1' }, title), line && h('div', { class: 'page-line', id: 'page-line' }, line)),
    actions.length > 0 && h('div', { class: 'actions' }, ...actions),
  );
}

/** What a page shows when there is nothing: what it is, why, and what to do. */
export function emptyState(name, title, text, ...actions) {
  return h('div', { class: 'empty' }, h('span', { class: 'empty-mark' }, icon(name)), h('h2', {}, title), h('p', {}, text), actions.length > 0 && h('div', { class: 'actions' }, ...actions));
}

/** Something to know, with a sign beside it: `info`, `warn` or `bad`. */
export function notice(tone, ...children) {
  return h('div', { class: `notice ${tone}` }, icon({ info: 'info', warn: 'alert', bad: 'alert' }[tone]), h('div', {}, ...children));
}

/** Rows that stand where the real ones will, so nothing jumps when they come. */
export function waiting(rows = 3) {
  return h('div', { class: 'bones', role: 'status' }, h('span', { class: 'only-heard' }, 'Loading…'), ...Array.from({ length: rows }, () => h('span', { class: 'bone', 'aria-hidden': 'true' })));
}

/** Cards in columns of their own, side by side in a wide window: the first column is the wider one. */
export function columnsOf(...columns) {
  return h('div', { class: 'columns' }, ...columns.map((cards) => h('div', { class: 'column' }, ...cards)));
}

/**
 * A table that becomes a list of cards on a phone: `columns` are `{label, className}` (a label for
 * people who hear the table can be `heard`), and each row `{key, cells, className, id}`. Its roles are
 * written out, since the phone's layout would otherwise take them away. `name` and the rows' keys stay
 * the same from one drawing to the next (motion.js).
 */
export function table({ name, label, columns, rows, className = '' }) {
  return h(
    'table',
    { role: 'table', class: `table ${className}`.trim(), 'aria-label': label, 'data-list': name },
    h('thead', { role: 'rowgroup' }, h('tr', { role: 'row' }, ...columns.map((c) => h('th', { role: 'columnheader', scope: 'col', class: c.className }, c.heard ? h('span', { class: 'only-heard' }, c.label) : c.label)))),
    h(
      'tbody',
      { role: 'rowgroup' },
      ...rows.map((row) =>
        h('tr', { role: 'row', class: row.className, id: row.id, 'data-move': `row:${name}/${row.key}`, 'data-table': `table ${className}`.trim() }, ...row.cells.map((cell, i) => h('td', { role: 'cell', class: columns[i].className, 'data-label': columns[i].heard ? null : columns[i].label }, cell))),
      ),
    ),
  );
}

/** Two lines in a cell: what matters, then the rest. */
export function twoLines(first, second, { title = null } = {}) {
  return h('span', { class: 'two', title }, h('span', { class: 'one' }, first), second && h('small', {}, second));
}

/** A name that may break after its signs where it has no room: `mio@` and `example.com`. */
export function breakable(name) {
  return name.split(/(?<=[@._+-])/).flatMap((part, i) => [i > 0 && h('wbr'), part]);
}

/** Short facts on a line, with a dot between them that isn't drawn where the line breaks. */
export function parts(...facts) {
  const said = facts.flat().filter((fact) => fact != null && fact !== false && fact !== '');
  return h('span', { class: 'parts' }, ...said.flatMap((fact, i) => [i > 0 && h('span', { class: 'only-heard' }, ', '), h('span', { class: 'part' }, fact)]));
}

/** A field with its label and a hint under it. */
export function field(label, control, hint = null) {
  const id = control.id;
  if (hint) control.setAttribute('aria-describedby', `${id}-hint`);
  return h('div', { class: 'field' }, h('label', { for: id }, label), control, hint && h('p', { class: 'hint', id: `${id}-hint` }, hint));
}

/** A menu of `options`: [value, text], or `{group, options}` for some of them under a name. */
export function select(id, label, options, value, onchange) {
  const one = ([v, text]) => h('option', { value: v }, text);
  const node = h('select', { id, 'aria-label': label, onchange: (event) => onchange(event.target.value) }, ...options.map((option) => (option.group ? h('optgroup', { label: option.group }, ...option.options.map(one)) : one(option))));
  node.value = value;
  // Set to something else than what it starts with, its first option: that shows.
  return h('span', { class: `select${value !== options[0][0] ? ' set' : ''}` }, node, icon('right', 'small'));
}

/** Buttons of which one is chosen, in a capsule: `options` are [value, text], with how many there are of
 * it when that helps. */
export function segmented(id, label, options, value, onchange) {
  return h(
    'div',
    { class: 'segmented', role: 'group', 'aria-label': label },
    ...options.map(([v, text, n]) => h('button', { type: 'button', id: `${id}-${v || 'all'}`, 'aria-pressed': v === value ? 'true' : 'false', onclick: () => onchange(v) }, v === value && pill(id), h('span', {}, text), n != null && [' ', h('small', {}, number(n))])),
  );
}

/** The mark of a choice: it glides from the one that was chosen to the one that is. */
export const pill = (of) => h('i', { class: 'pill', 'aria-hidden': 'true', 'data-move': `mark:${of}` });

/** A switch: the box itself is there for the keyboard and screen readers, the track and its knob show it. */
export function toggle({ id, label, hint, checked, onchange }) {
  return h(
    'label',
    { class: 'switch' },
    h('span', {}, label),
    h('input', { type: 'checkbox', role: 'switch', id, 'aria-describedby': hint, checked, onchange: (event) => onchange(event.target.checked) }),
    h('span', { class: 'track', 'aria-hidden': 'true' }, h('i', { 'data-move': `mark:${id}`, 'data-spring': 'snappy' })),
  );
}

/** A section that a tab chooses: `at` is its place among them, so that it comes from its side. */
export const section = (name, at, ...children) => h('div', { class: 'part', 'data-move': `part:${name}`, 'data-is': String(at) }, ...children);

/** The same choice as buttons side by side, or as a menu where a phone has no room for them. */
export function choice(id, label, options, value, onchange) {
  const counted = options.map(([v, text, n]) => [v, n == null ? text : `${text} (${number(n)})`]);
  return h('div', { class: 'choice' }, segmented(id, label, options, value, onchange), select(`${id}-menu`, label, counted, value, onchange));
}

/** One of a few things, each with a line that says what it means: `options` are `{value, title, text,
 * icon, mark}`. What is chosen counts at once. */
export function choices({ id, label, options, value, onchange }) {
  return h(
    'div',
    { class: 'choices', role: 'radiogroup', 'aria-label': label },
    ...options.map((option) =>
      h(
        'label',
        { class: 'option' },
        h('input', { type: 'radio', name: id, id: `${id}-${option.value}`, value: option.value, checked: option.value === value, 'aria-labelledby': `${id}-${option.value}-title`, 'aria-describedby': `${id}-${option.value}-text`, onchange: () => onchange(option.value) }),
        option.icon ? h('span', { class: 'mark-icon' }, icon(option.icon)) : h('span', { class: 'ring', 'aria-hidden': 'true' }),
        h('span', { class: 'two' }, h('span', { class: 'one', id: `${id}-${option.value}-title` }, option.title, option.mark && badge(option.mark, 'good')), h('small', { id: `${id}-${option.value}-text` }, option.text)),
      ),
    ),
  );
}

/** Puts `children` into `box`, where they move from where they were (motion.js), and the focus (and the
 * caret) back on the element that had it, found by its id. */
export function draw(box, ...children) {
  const had = box.contains(document.activeElement) ? document.activeElement : null;
  const caret = had?.matches('input:is([type="search"], [type="text"], [type="url"])') ? [had.selectionStart, had.selectionEnd] : null;
  const next = children.flat(Infinity).filter((child) => child != null && child !== false);
  moving(box, () => box.replaceChildren(...next), next);
  const now = had?.id ? document.getElementById(had.id) : null;
  now?.focus({ preventScroll: true });
  if (now && caret) now.setSelectionRange(...caret);
}

// ---- the message line ----------------------------------------------------------------------------

/** Says how something went, in the line over the page; '' takes it away. It stays until the next
 * thing happens or it is closed: it may hold what the owner has to do. */
export function say(text, ok = false) {
  const line = document.getElementById('message');
  if (!text) lift(line);
  line.replaceChildren();
  line.hidden = !text;
  if (!text) return;
  line.className = `message ${ok ? 'ok' : 'bad'}`;
  line.append(
    icon(ok ? 'check' : 'alert'),
    // The words alone are what a screen reader is told: they come in after the line is there.
    h('p', { role: ok ? 'status' : 'alert' }, text),
    iconButton('close', 'Close This Message', { kind: 'ghost', onclick: () => say('') }),
  );
  drop(line);
}

/** Copies `text`; false when the browser doesn't allow it. */
export async function copyText(text) {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    return false;
  }
}

/** A text to copy, with its button; how it went stands beside it for a moment. */
export function copyable(text, { id, label = 'Copy', className = '' } = {}) {
  const code = h('code', { id }, text);
  const said = h('span', { class: 'copied', role: 'status' });
  const copy = iconButton('copy', label, {
    id: `${id}-copy`,
    onclick: async () => {
      const done = await copyText(text);
      // Not allowed: the text is selected, for the keyboard.
      if (!done) getSelection()?.selectAllChildren(code);
      said.textContent = done ? 'Copied' : 'Press Ctrl+C or ⌘C to copy it';
      copy.replaceChildren(icon(done ? 'check' : 'copy'));
      if (done) springUp(copy.firstChild);
      setTimeout(() => {
        said.textContent = '';
        copy.replaceChildren(icon('copy'));
      }, 2500);
    },
  });
  return h('span', { class: `copyable ${className}`.trim() }, code, copy, said);
}

// ---- doing things --------------------------------------------------------------------------------

/**
 * Does what the owner asked for, one thing at a time: `work` returns what to say once it is done. Its
 * button shows that it is at work; an error goes to `failed`, else to the message line. True when it
 * went well.
 */
export async function act(work, { failed = say } = {}) {
  if (app.busy) return false;
  const pressed = document.activeElement?.closest?.('button') ?? document.querySelector('dialog[open] [type="submit"]');
  app.busy = true;
  document.body.classList.add('busy');
  pressed?.setAttribute('aria-busy', 'true');
  say('');
  try {
    const said = await work();
    if (typeof said === 'string') say(said, true);
    return true;
  } catch (error) {
    failed(words(error));
    return false;
  } finally {
    app.busy = false;
    document.body.classList.remove('busy');
    pressed?.removeAttribute('aria-busy');
    app.changed();
  }
}

// ---- dialogs -------------------------------------------------------------------------------------

/**
 * Opens a dialog over the page: `body` its contents, `actions(close)` its buttons. With `work`, it is
 * a form: submitting it does `work(form)`, whose words go to the message line once the dialog has
 * closed, or, when it fails, into the dialog; work that returns false leaves it open. Escape and
 * Cancel close it. Returns what `close` was given (true after `work`, undefined when the owner closed
 * it).
 */
export function dialog({ title, body, actions, work = null, className = '' }) {
  const opener = document.activeElement?.id;
  return new Promise((resolve) => {
    let result;
    let working = false;
    const close = (value) => {
      result = value;
      sink(sheet, () => sheet.close());
    };
    const failure = h('p', { class: 'failure', role: 'alert', hidden: true });
    const fail = (text) => {
      failure.hidden = !text;
      failure.textContent = text;
    };
    const heading = h('h2', { id: 'dialog-title' }, title);
    const inside = [heading, ...[body].flat(), failure, h('div', { class: 'actions' }, ...actions(close))];
    const onsubmit = async (event) => {
      event.preventDefault();
      const form = event.target;
      fail('');
      let said;
      working = true;
      const done = await act(
        async () => {
          said = await work(form);
        },
        { failed: fail },
      );
      working = false;
      // `false` keeps it open: the answer is in the dialog itself.
      if (!done || said === false) return;
      close(true);
      if (typeof said === 'string') say(said, true);
    };
    const sheet = h('dialog', { class: `sheet ${className}`.trim(), 'aria-labelledby': 'dialog-title' }, work ? h('form', { novalidate: true, onsubmit }, ...inside) : h('div', { class: 'inside' }, ...inside));
    sheet.addEventListener('cancel', (event) => {
      // Closed here, so that it leaves as it does by its buttons. While it is at work it stays: what comes
      // of it is said here.
      event.preventDefault();
      if (!working) close();
    });
    sheet.addEventListener('close', () => {
      sheet.remove();
      // The page may have been drawn again meanwhile: back to the button, or to the page's title.
      if (opener) (document.getElementById(opener) ?? document.getElementById('page-title'))?.focus({ preventScroll: true });
      resolve(result);
    });
    document.body.append(sheet);
    sheet.showModal();
    rise(sheet);
    follow(sheet, heading, () => {
      if (!working) close();
      return !working;
    });
  });
}

/** Asks before something the owner can't simply undo; true when they said yes. `also`: a second thing to
 * know, `{text, link, href}`, with the way to where the owner does something about it. */
export async function sure({ title, text, action, danger = true, also = null }) {
  const yes = await dialog({
    title,
    body: [h('p', {}, text), also && h('p', {}, also.text)].filter(Boolean),
    className: 'small',
    actions: (close) => [also && linkButton(also.link, also.href, { kind: 'ghost', onclick: () => close(false) }), button('Cancel', { onclick: () => close(false) }), button(action, { kind: danger ? 'danger solid' : 'primary', id: 'dialog-yes', onclick: () => close(true) })].filter(Boolean),
  });
  return yes === true;
}
