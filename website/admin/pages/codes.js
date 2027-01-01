// Codes: every code in the list with its status, expiry, device limit and use; New Code and Check a
// Code. A code's name opens its own page (code.js).

import { addCode, app, checkCode, codes as rowsOfCodes, expiryOf, limitOf, loadAccounts, loadOverview } from '../app.js';
import { meter } from '../charts.js';
import { display, hashCode, normalise } from '../codes.js';
import { formatDay, formatExpiry } from '../format.js';
import { SOON, filterCodes } from '../model.js';
import { button, card, copyable, dialog, draw, emptyState, field, h, icon, linkButton, pageHead, segmented, table, timeAgo } from '../ui.js';
import { listLine, statusBadge } from './parts.js';

/** What a code's row is called. */
function nameOf(row) {
  if (row.sealed) return h('em', {}, 'Sealed with another key');
  return row.note || 'No note';
}

function expiryCell({ entry, status }) {
  if (entry.expires_ms == null) return h('span', { class: 'quiet' }, 'Never');
  const soon = status === 'active' && entry.expires_ms - app.now() <= SOON;
  return h('span', { class: soon ? 'soon' : null }, soon && icon('clock', 'small'), formatExpiry(entry.expires_ms));
}

function results() {
  const { filters } = app;
  const all = rowsOfCodes();
  const rows = filterCodes(all, filters.codes);
  if (!all.length) {
    return emptyState('codes', 'No Codes Yet', 'Make the first code and give it to its holder. The list is made with it, on its own branch of the repository.', button('New Code', { kind: 'primary', icon: 'plus', id: 'first-code', onclick: () => void newCode() }));
  }
  if (!rows.length) {
    return h('p', { class: 'nothing' }, filters.codes.hash ? 'That code is not listed.' : 'No code matches.');
  }
  return table({
    label: 'Codes',
    className: 'codes',
    columns: [{ label: 'Note', className: 'main' }, { label: 'Status', className: 'state' }, { label: 'Expires' }, { label: 'Devices' }, { label: 'Last Use' }, { label: 'Added' }, { label: 'Open', heard: true, className: 'end' }],
    rows: rows.map((row) => ({
      className: `open${row.status === 'active' ? '' : ' dim'}`,
      cells: [
        h(
          'a',
          { href: `#/codes/${row.hash}`, class: 'over-row', id: `code-${row.hash.slice(0, 12)}` },
          nameOf(row),
          row.entry.lock == null && h('span', { class: 'tag', title: 'Made before v0.1.1: no device limit can apply until it has a lock.' }, icon('lock', 'small'), 'No lock'),
          row.account && h('span', { class: 'tag', title: `Joined to the account “${row.account.name}”.` }, icon('person', 'small'), h('span', { class: 'only-heard' }, ', joined to the account '), row.account.name),
        ),
        statusBadge(row.status),
        expiryCell(row),
        meter(app.server && app.overview.data ? row.active : null, row.entry.devices ?? null),
        app.server ? (row.last_ms ? timeAgo(row.last_ms, app.now()) : h('span', { class: 'quiet' }, app.overview.data ? 'Not used yet' : '—')) : h('span', { class: 'quiet' }, '—'),
        h('span', { class: 'quiet' }, row.entry.added ? formatDay(row.entry.added) : '—'),
        icon('right', 'small'),
      ],
    })),
  });
}

/** Draws only the results again: the search field keeps what is being typed in it. */
function redraw() {
  const box = document.getElementById('codes-results');
  if (box) draw(box, results());
  for (const option of document.querySelectorAll('#codes-status button')) option.setAttribute('aria-pressed', String(option.id === `codes-status-${app.filters.codes.status || 'all'}`));
}

async function search(text) {
  const { codes } = app.filters;
  codes.text = text;
  const code = normalise(text);
  // A whole code: the one with its fingerprint.
  codes.hash = code ? await hashCode(code) : null;
  if (codes.text === text) redraw();
}

export const codes = {
  title: 'Codes',
  load() {
    if (!app.server) return;
    if (app.overview.stale) void loadOverview();
    if (app.accounts.stale) void loadAccounts();
  },
  view() {
    const { codes: filter } = app.filters;
    const any = (app.list?.codes.length ?? 0) > 0;
    return [
      pageHead('Codes', {
        line: listLine(),
        actions: [any && button('Check a Code', { icon: 'verify', kind: 'folds', id: 'check-a-code', onclick: () => void checkACode() }), any && button('New Code', { kind: 'primary', icon: 'plus', id: 'new-code', onclick: () => void newCode() })].filter(Boolean),
      }),
      any &&
        h(
          'div',
          { class: 'filters' },
          h('span', { class: 'search' }, icon('search'), h('input', { type: 'search', id: 'codes-search', 'aria-label': 'Search Codes', placeholder: 'Search notes, or paste a code', autocomplete: 'off', spellcheck: 'false', value: filter.text, oninput: (event) => void search(event.target.value) })),
          h(
            'div',
            { id: 'codes-status' },
            segmented('codes-status', 'Status', [['', 'All'], ['active', 'Active'], ['expired', 'Expired'], ['removed', 'Removed']], filter.status, (status) => {
              filter.status = status;
              redraw();
            }),
          ),
        ),
      card(null, { className: 'flush' }, h('div', { id: 'codes-results', 'aria-busy': app.overview.loading && app.overview.data ? 'true' : null }, results())),
      !app.server && any && h('p', { class: 'hint under' }, 'Without the Pro server, apps don’t sign devices in: limits don’t apply, and there is no use to show. ', h('a', { href: '#/server' }, 'Set Up the Pro Server')),
    ];
  },
};

/**
 * New Code: who it is for, its limit and its expiry; then the code, to copy. `from` fills the form in
 * (a replacement for another code).
 */
export async function newCode(from = {}) {
  let made = null;
  const added = await dialog({
    title: from.title ?? 'New Code',
    body: [
      from.hint && h('p', { class: 'hint' }, from.hint),
      field('Note', h('input', { id: 'note', type: 'text', autocomplete: 'off', value: from.note ?? '' }), 'Who the code is for. Encrypted with a key only your signing key gives; apps never read it.'),
      h(
        'div',
        { class: 'pair' },
        field('Device Limit', h('input', { id: 'limit', type: 'number', min: '1', max: '1000', inputmode: 'numeric', value: from.devices === null ? '' : String(from.devices ?? 3) }), 'How many devices may be signed in at once. Empty: no limit.'),
        field('Expires', h('input', { id: 'expires', type: 'date', value: from.expires ?? '' }), 'Optional. The code works through this day (UTC).'),
      ),
      !app.server && h('p', { class: 'hint' }, 'Limits apply only with the Pro server: until then the code works on any number of devices.'),
    ],
    actions: (close) => [button('Cancel', { onclick: () => close() }), button('Add Code', { kind: 'primary', type: 'submit', id: 'add' })],
    work: async (form) => {
      made = await addCode({ note: form.querySelector('#note').value.trim(), devices: limitOf(form.querySelector('#limit').value), expires_ms: expiryOf(form.querySelector('#expires').value) });
      return made.said;
    },
  });
  if (!added || !made) return null;
  await dialog({
    title: 'The New Code',
    className: 'code-made',
    body: [
      copyable(display(made.code), { id: 'new-code-text', className: 'big', label: 'Copy the Code' }),
      h('p', {}, 'Copy it and give it to its holder. Its page can show it again.'),
      h('p', { class: 'hint' }, 'Apps accept it within about 5 minutes.', from.after && ` ${from.after}`),
    ],
    actions: (close) => [linkButton('Open Its Page', `#/codes/${made.hash}`, { onclick: () => close() }), button('Done', { kind: 'primary', id: 'done', onclick: () => close() })],
  });
  return made;
}

/** Check a Code: what the list says about one that someone holds. */
function checkACode() {
  const result = h('p', { id: 'check-result', role: 'status' });
  let done = () => {};
  return dialog({
    title: 'Check a Code',
    body: [field('Code', h('input', { id: 'check-code', type: 'text', autocomplete: 'off', spellcheck: 'false', placeholder: 'XXXXX-XXXXX-XXXXX-XXXXX' }), 'What the list says about it. It is looked up on this page: nothing is sent.'), result],
    actions: (close) => {
      done = close;
      return [button('Close', { onclick: () => close() }), button('Check', { kind: 'primary', type: 'submit', id: 'check' })];
    },
    work: async (form) => {
      const { text, hash } = await checkCode(form.querySelector('#check-code').value);
      result.replaceChildren(text, ...(hash ? [' ', h('a', { href: `#/codes/${hash}`, onclick: () => done() }, 'Open Its Page')] : []));
      return false;
    },
  });
}
