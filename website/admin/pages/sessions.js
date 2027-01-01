// Sessions: every device signed in with a code or an account, all of them together, with a search and
// filters. The page has all of them and filters here, so nothing it is asked leaves the browser.

import { app, hasAccounts, loadAccounts, loadSessions, sessions as rowsOfSessions } from '../app.js';
import { SYSTEMS, count, number, systemName } from '../format.js';
import { ALL_SESSIONS, SESSION_STATES, countriesOf, filterSessions, isIn } from '../model.js';
import { button, card, draw, emptyState, h, icon, linkButton, pageHead, segmented, select } from '../ui.js';
import { answered, noServer, sessionTable, whoseLabel, whoseOptions } from './parts.js';

const PAGE = 50;

const filtered = () => Object.entries(ALL_SESSIONS).some(([name, value]) => app.filters.sessions[name] !== value);

function results() {
  const all = rowsOfSessions();
  if (!all.length) return emptyState('sessions', 'No Sessions Yet', app.list?.server ? `A device shows here once it signs in${hasAccounts() ? ' to an account, or' : ''} with a code: when the code is entered, or when a device that has it already is signed in (it is asked once, after its next launch).` : 'The list doesn’t name the server yet, so the apps don’t know it.', !app.list?.server && linkButton('Open the Server Page', '#/server'));
  const rows = filterSessions(all, app.filters.sessions, app.now());
  if (!rows.length) return h('div', { class: 'nothing' }, h('p', {}, 'No session matches.'), button('Clear Filters', { id: 'clear-filters-empty', onclick: clear }));
  const shown = rows.slice(0, app.shown.sessions);
  return [
    sessionTable(shown, { label: 'Sessions' }),
    rows.length > shown.length &&
      h(
        'div',
        { class: 'more' },
        h('span', { class: 'hint' }, `${number(shown.length)} of ${number(rows.length)}`),
        button('Show More', {
          id: 'sessions-more',
          onclick: () => {
            app.shown.sessions += PAGE;
            redraw();
          },
        }),
      ),
  ];
}

/** "12 signed in · 4 not", of what the filters leave. */
function line() {
  const rows = filterSessions(rowsOfSessions(), app.filters.sessions, app.now());
  const signedIn = rows.filter((row) => isIn(row.state)).length;
  const more = app.sessions.data?.more ? ` · the ${number(app.sessions.data.sessions.length)} used last` : '';
  return `${count(rows.length, 'session')}: ${number(signedIn)} signed in, ${number(rows.length - signedIn)} not${more}`;
}

/** Draws the results again, and leaves the filters alone: what is being typed stays. */
function redraw() {
  const box = document.getElementById('sessions-results');
  if (box) draw(box, results());
  const said = document.getElementById('sessions-line');
  if (said) said.textContent = line();
  const reset = document.getElementById('clear-filters');
  if (reset) reset.hidden = !filtered();
}

function set(name, value) {
  app.filters.sessions[name] = value;
  app.shown.sessions = PAGE;
  // Its field shows what it is set to: drawn again but for the one being typed in.
  if (name === 'text') redraw();
  else app.changed();
}

function clear() {
  app.filters.sessions = { ...ALL_SESSIONS };
  app.shown.sessions = PAGE;
  app.changed();
}

function filters() {
  const filter = app.filters.sessions;
  const all = rowsOfSessions();
  const systems = Object.keys(SYSTEMS).filter((platform) => all.some((row) => row.platform === platform));
  const used = new Set(all.map((row) => row.hash));
  const reset = button('Clear Filters', { icon: 'close', id: 'clear-filters', kind: 'ghost', onclick: clear });
  reset.hidden = !filtered();
  return h(
    'div',
    { class: 'filters', role: 'group', 'aria-label': 'Filters' },
    h('span', { class: 'search' }, icon('search'), h('input', { type: 'search', id: 'sessions-search', 'aria-label': 'Search Sessions', placeholder: hasAccounts() ? 'Search device, name, note, place or address' : 'Search device, note, place or address', autocomplete: 'off', spellcheck: 'false', value: filter.text, oninput: (event) => set('text', event.target.value) })),
    segmented('sessions-days', 'Last Use', [[0, 'Any Time'], [1, '24 Hours'], [7, '7 Days'], [30, '30 Days']], filter.days, (days) => set('days', days)),
    h(
      'div',
      { class: 'selects' },
      select(
        'sessions-code',
        whoseLabel(),
        whoseOptions(hasAccounts() ? 'Codes and Accounts' : 'All Codes', {
          more: [
            ['codes', 'Every Code'],
            ['accounts', 'Every Account'],
          ],
          of: (hash) => used.has(hash),
        }),
        filter.code,
        (value) => set('code', value),
      ),
      select('sessions-system', 'System', [['', 'All Systems'], ...systems.map((platform) => [platform, systemName(platform)])], filter.system, (value) => set('system', value)),
      select('sessions-place', 'Place', [['', 'All Places'], ...countriesOf(all).map(({ code, name }) => [code, name])], filter.country, (value) => set('country', value)),
      select('sessions-state', 'State', [['', 'All States'], ...Object.entries(SESSION_STATES).filter(([state]) => all.some((row) => row.state === state))], filter.state, (value) => set('state', value)),
      reset,
    ),
  );
}

export const sessions = {
  title: 'Sessions',
  load() {
    if (!app.server) return;
    if (app.sessions.stale) void loadSessions();
    // Whose they are.
    if (app.accounts.stale) void loadAccounts();
  },
  view() {
    if (!app.server) return [pageHead('Sessions'), card(null, {}, noServer('Every device that uses a code or an account: its system and model, its place, its first sign-in and its last use. The Pro server records them.'))];
    const any = rowsOfSessions().length > 0;
    return [
      pageHead('Sessions', { line: any ? h('span', { id: 'sessions-line', role: 'status' }, line()) : `Every device that uses a code${hasAccounts() ? ' or an account' : ''}` }),
      any && filters(),
      card(null, { className: 'flush' }, ...answered(app.sessions, loadSessions, () => h('div', { id: 'sessions-results' }, results()), 6)),
      any && h('p', { class: 'hint under' }, 'A session is kept for 90 days after its last use, its address and place for 30. The place is what the address suggests: it can be wrong.'),
    ];
  },
};
