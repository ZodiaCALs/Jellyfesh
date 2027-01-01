// The control panel's charts, made of plain elements: columns for a count on each day, bars for a
// ranking, a meter for "2 of 3" and tiles for single numbers. One hue for every mark, since no chart
// here has more than one series; what a column says by its height can be read with the pointer, with
// the arrow keys, or as a table.

import { number, shortDay } from './format.js';
import { button, h } from './ui.js';

/** The charts shown as tables, by their id: kept while the page is redrawn. */
const asTable = new Set();

/** The steps of a scale from 0 that holds `most`: whole numbers, at most four of them. */
export function scale(most) {
  let step = 1;
  for (let unit = 1; most / step > 4; unit *= 10) {
    for (const times of [1, 2, 5]) {
      step = unit * times;
      if (most / step <= 4) break;
    }
  }
  const top = Math.max(step, Math.ceil(most / step) * step);
  return Array.from({ length: top / step + 1 }, (_, i) => i * step);
}

/** Which of `n` days have their name under the chart: the last, and every so many before it. */
export function labelled(n) {
  const every = n <= 7 ? 1 : n <= 31 ? 7 : 21;
  return Array.from({ length: n }, (_, i) => (n - 1 - i) % every === 0);
}

const longDay = (day) => {
  const [y, m, d] = day.split('-').map(Number);
  return new Date(Date.UTC(y, m - 1, d)).toLocaleDateString('en-GB', { weekday: 'long', day: 'numeric', month: 'long', timeZone: 'UTC' });
};

/**
 * A column for each day. `rows` are `[{day, value, parts: [{name, value}]}]`, `unit` gives a value
 * with its word ("3 uses"), `label` says what the chart shows, and `parts` are told in the tooltip and
 * the table (a day's uses by system).
 */
export function columns({ id, label, rows, unit, redraw }) {
  const most = Math.max(...rows.map((row) => row.value));
  const total = rows.reduce((n, row) => n + row.value, 0);
  const highest = rows.findIndex((row) => row.value === most);
  const table = asTable.has(id);
  const toggle = button(table ? 'Show Chart' : 'Show Table', {
    kind: 'ghost small',
    icon: table ? 'chart' : 'table',
    id: `${id}-toggle`,
    onclick: () => {
      if (table) asTable.delete(id);
      else asTable.add(id);
      redraw();
    },
  });
  if (table) return { toggle, node: tableOf(rows, label, unit) };

  const steps = scale(most);
  const top = steps.at(-1);
  const names = labelled(rows.length);
  const tip = h('div', { class: 'tip', id: `${id}-tip`, hidden: true });
  const spoken = h('p', { class: 'only-heard', role: 'status' });
  const slots = rows.map((row, i) =>
    h(
      'span',
      { class: 'slot' },
      row.value > 0 && h('span', { class: 'mark', style: { height: `${(row.value / top) * 100}%` }, 'data-move': `bar:${id}/${row.day}` }),
      i === highest && row.value > 0 && h('b', { style: { bottom: `calc(${(row.value / top) * 100}% + 3px)` } }, number(row.value)),
    ),
  );
  const plot = h('div', { class: 'slots' }, ...slots);
  let shown = -1;
  const show = (i) => {
    if (i === shown) return;
    slots[shown]?.classList.remove('on');
    shown = i;
    if (i < 0) {
      tip.hidden = true;
      return;
    }
    slots[i].classList.add('on');
    tip.replaceChildren(
      h('strong', {}, unit(rows[i].value)),
      h('span', {}, longDay(rows[i].day)),
      ...(rows[i].parts ?? []).map((part) => h('span', { class: 'line' }, part.name, h('b', {}, number(part.value)))),
    );
    tip.hidden = false;
    // Beside the day, on the side with more room, so its own column stays in sight.
    const [from, to] = [(i / rows.length) * plot.clientWidth, ((i + 1) / rows.length) * plot.clientWidth];
    const left = to + tip.offsetWidth + 8 <= plot.clientWidth ? to + 8 : from - tip.offsetWidth - 8;
    tip.style.left = `${Math.round(plot.offsetLeft + Math.max(left, 0))}px`;
  };
  const at = (event) => {
    const box = plot.getBoundingClientRect();
    return Math.min(rows.length - 1, Math.max(0, Math.floor(((event.clientX - box.left) / box.width) * rows.length)));
  };
  const chart = h(
    'div',
    {
      class: 'chart',
      id,
      tabindex: '0',
      role: 'group',
      'aria-label': `${label}: ${unit(total)} in ${rows.length} days${most ? `, the most on ${longDay(rows[highest].day)} (${number(most)})` : ''}. The arrow keys read each day.`,
      onpointermove: (event) => show(at(event)),
      onpointerleave: () => show(-1),
      onblur: () => show(-1),
      onkeydown: (event) => {
        const to = { ArrowLeft: shown < 0 ? rows.length - 1 : shown - 1, ArrowRight: shown + 1, Home: 0, End: rows.length - 1, Escape: -1 }[event.key];
        if (to === undefined) return;
        event.preventDefault();
        show(to < 0 ? (event.key === 'Escape' ? -1 : 0) : Math.min(to, rows.length - 1));
        spoken.textContent = shown < 0 ? '' : `${longDay(rows[shown].day)}: ${unit(rows[shown].value)}`;
      },
    },
    h('div', { class: 'grid', 'aria-hidden': 'true' }, ...steps.map((step) => h('span', { style: { bottom: `${(step / top) * 100}%` } }, h('i', {}, number(step))))),
    plot,
    h('div', { class: 'days', 'aria-hidden': 'true' }, ...rows.map((row, i) => names[i] && h('span', { style: { left: `${((i + 0.5) / rows.length) * 100}%` }, class: i === rows.length - 1 ? 'last' : null }, i === rows.length - 1 ? 'Today' : shortDay(row.day)))),
    tip,
    spoken,
  );
  return { toggle, node: chart };
}

/** The same numbers as a table, the newest day first. */
function tableOf(rows, label, unit) {
  return h(
    'div',
    { class: 'chart-table', tabindex: '0', role: 'group', 'aria-label': label },
    h(
      'table',
      { class: 'plain' },
      h('thead', {}, h('tr', {}, h('th', { scope: 'col' }, 'Day (UTC)'), h('th', { scope: 'col', class: 'number' }, unit(null)), h('th', { scope: 'col' }, 'By System'))),
      h(
        'tbody',
        {},
        ...[...rows].reverse().map((row) => h('tr', {}, h('th', { scope: 'row' }, shortDay(row.day)), h('td', { class: 'number' }, number(row.value)), h('td', {}, (row.parts ?? []).map((part) => `${part.name} ${number(part.value)}`).join(', ')))),
      ),
    ),
  );
}

/**
 * A ranking: `rows` are `[{name, value, detail, mark}]`, the largest first, each with its number at
 * the bar's end (`mark`: an icon before the name). It is a table, so it reads as one. Past `most`
 * rows the rest are one row, "Others".
 */
export function bars({ label, of, unit, rows, most = 6 }) {
  const shown = rows.length > most ? [...rows.slice(0, most - 1), rest(rows.slice(most - 1))] : rows;
  const top = Math.max(...shown.map((row) => row.value));
  return h(
    'table',
    { class: 'bars', 'aria-label': label },
    h('thead', {}, h('tr', {}, h('th', { scope: 'col' }, of), h('th', { scope: 'col' }, unit))),
    h(
      'tbody',
      {},
      ...shown.map((row) =>
        h(
          'tr',
          {},
          h('th', { scope: 'row', title: row.detail ? `${row.name}: ${row.detail}` : null }, row.mark, h('span', { class: 'two' }, h('span', { class: 'one' }, row.name), row.detail && h('small', {}, row.detail))),
          h('td', {}, h('span', { class: 'bar' }, h('i', { 'aria-hidden': 'true', style: { width: `${(row.value / top) * 100}%` }, 'data-move': `bar:${label}/${row.name}`, 'data-from': 'left' }), h('b', {}, number(row.value)))),
        ),
      ),
    ),
  );
}

function rest(rows) {
  return { name: 'Others', value: rows.reduce((n, row) => n + row.value, 0), detail: rows.map((row) => row.name).join(', ') };
}

/** How many devices of a limit are taken: "2 of 3" over a bar; without a limit, only the number. `of`: whose
 * they are. */
export function meter(used, limit, of) {
  const over = limit != null && used > limit;
  return h(
    'span',
    { class: `meter${over ? ' over' : ''}` },
    h('span', {}, limit == null ? (used == null ? '—' : number(used)) : `${used == null ? '—' : number(used)} of ${number(limit)}`),
    limit != null && used != null && h('i', { 'aria-hidden': 'true' }, used > 0 && h('i', { style: { width: `${Math.min(1, used / limit) * 100}%` }, 'data-move': `bar:meter-${of}/${of}`, 'data-from': 'left' })),
  );
}

/** One number with its name: a link when `href` says where the rest of it is. */
export function tile({ label, value, detail = null, href = null }) {
  const n = Number(String(value).replaceAll(',', ''));
  const inside = [h('span', { class: 'tile-label' }, label), h('span', { class: 'tile-value', ...(Number.isFinite(n) ? { 'data-move': `run:tile/${label}`, 'data-to': String(n) } : {}) }, value), detail && h('span', { class: 'tile-detail' }, detail)];
  return h(href ? 'a' : 'div', { class: 'tile', href, 'data-move': `row:tiles/${label}` }, ...inside);
}
