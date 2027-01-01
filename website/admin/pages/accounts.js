// Accounts: who may make one, and every account with its Pro, its devices and its last use, with a
// search, filters and sorting; New Account, and the name and password it shows once with the words to
// send. An account's name opens its own page (account.js).

import { DEVICES } from '../accounts.js';
import { accounts as rowsOfAccounts, addAccount, app, expiryOf, limitOf, loadAccounts, loadOverview, noteOf, setSignUp } from '../app.js';
import { meter } from '../charts.js';
import { utcDay } from '../codes.js';
import { DAY, count, number } from '../format.js';
import { LANGUAGES, letter } from '../letter.js';
import { ACCOUNT_FILTERS, ACCOUNT_SORTS, countAccounts, filterAccounts, sortAccounts } from '../model.js';
import { springUp } from '../motion.js';
import { NAME_RULE } from '../server.js';
import { act, badge, breakable, button, card, choice, choices, copyText, copyable, dialog, draw, emptyState, field, h, icon, linkButton, notice, pageHead, section, segmented, select, table, timeAgo, twoLines } from '../ui.js';
import { answered, dayOf, noServer, proBadge } from './parts.js';

/** How many accounts are shown at first, and with each Show More. */
const PAGE = 50;

// ---- who may make one ------------------------------------------------------------------------------

const SIGN_UP = [
  { value: 'code', title: 'With a Code', text: 'People make an account in the app with a code that works. The code belongs to it from then on.' },
  { value: 'open', title: 'Anyone', text: 'Anyone can make an account in the app. It has no Pro until you turn it on, or a code is added to it.' },
  { value: 'off', title: 'Only Me', text: 'You make every account here, and send its name and password.' },
];

/** What was chosen while the one before was still being saved: the keyboard goes through them all. */
let next = null;

async function allow(value) {
  next = value;
  if (app.busy) return;
  while (next !== null) {
    const now = next;
    next = null;
    await act(() => setSignUp(now));
  }
}

function signUp(value) {
  return card('People Can Make Accounts', { id: 'sign-up', className: 'gap-after' }, choices({ id: 'sign-up', label: 'People Can Make Accounts', options: SIGN_UP, value, onchange: (wanted) => void allow(wanted) }));
}

// ---- the list ------------------------------------------------------------------------------------

/** The accounts the search and the filter leave, in the order chosen. */
function found() {
  const filter = app.filters.accounts;
  return sortAccounts(filterAccounts(rowsOfAccounts(), filter, app.now(), noteOf), filter.by);
}

function results() {
  const all = rowsOfAccounts();
  if (!all.length) {
    return emptyState('accounts', 'No Accounts Yet', 'Make one and send its name and password. Or let people make their own in Jellyfesh: Settings › Extensions › Jellyfesh Pro › Sign In….', button('New Account…', { kind: 'primary', icon: 'plus', id: 'first-account', onclick: () => void newAccount() }));
  }
  const rows = found();
  if (!rows.length) return h('div', { class: 'nothing' }, h('p', {}, 'No account matches.'), button('Show All Accounts', { id: 'clear-accounts', onclick: clear }));
  const shown = rows.slice(0, app.shown.accounts);
  return [
    table({
      name: 'accounts',
      label: 'Accounts',
      className: 'accounts',
      columns: [{ label: 'Name', className: 'main' }, { label: 'Pro', className: 'state' }, { label: 'Devices' }, { label: 'Last Use' }, { label: 'Made' }, { label: 'Open', heard: true, className: 'end' }],
      rows: shown.map((row) => ({
        key: row.id,
        className: `open${row.pro && !row.blocked ? '' : ' dim'}`,
        cells: [
          h('a', { href: `#/accounts/${row.id}`, class: 'over-row', id: `account-${row.id.slice(0, 12)}` }, twoLines(breakable(row.name), row.sealed ? h('em', {}, 'Sealed with another key') : row.note)),
          row.blocked ? badge('Blocked', 'bad', row.id) : proBadge(row),
          meter(row.active, row.limit, row.id),
          row.last_ms ? timeAgo(row.last_ms, app.now()) : h('span', { class: 'quiet' }, 'Not used yet'),
          h('span', { class: 'quiet' }, twoLines(dayOf(row.made_ms), row.made_by === 'owner' ? 'By you' : 'In the app')),
          icon('right', 'small'),
        ],
      })),
    }),
    rows.length > shown.length &&
      h(
        'div',
        { class: 'more' },
        h('span', { class: 'hint' }, `${number(shown.length)} of ${number(rows.length)}`),
        button('Show More', {
          id: 'accounts-more',
          onclick: () => {
            app.shown.accounts += PAGE;
            redraw();
          },
        }),
      ),
  ];
}

/** Draws only the results again: the search field keeps what is being typed in it. */
function redraw() {
  const box = document.getElementById('accounts-results');
  if (box) draw(box, results());
}

function set(name, value) {
  app.filters.accounts[name] = value;
  app.shown.accounts = PAGE;
  // Its field shows what it is set to: drawn again but for the one being typed in.
  if (name === 'text') redraw();
  else app.changed();
}

function clear() {
  Object.assign(app.filters.accounts, { text: '', show: '' });
  app.shown.accounts = PAGE;
  app.changed();
}

function filters(rows) {
  const filter = app.filters.accounts;
  const many = Object.fromEntries(Object.keys(ACCOUNT_FILTERS).map((show) => [show, filterAccounts(rows, { text: '', show }, app.now()).length]));
  return h(
    'div',
    { class: 'filters one-line', role: 'group', 'aria-label': 'Filters' },
    h('span', { class: 'search' }, icon('search'), h('input', { type: 'search', id: 'accounts-search', 'aria-label': 'Search Accounts', placeholder: 'Name or note', autocomplete: 'off', spellcheck: 'false', value: filter.text, oninput: (event) => set('text', event.target.value) })),
    choice('accounts-show', 'Show', Object.entries(ACCOUNT_FILTERS).map(([show, name]) => [show, name, many[show]]), filter.show, (show) => set('show', show)),
    h('div', { class: 'selects' }, select('accounts-sort', 'Sort', Object.entries(ACCOUNT_SORTS), filter.by, (by) => set('by', by))),
  );
}

/** "24 accounts: 18 have Pro, 3 wait for it". */
function line(rows) {
  const { total, pro, waiting, blocked } = countAccounts(rows);
  const rest = [`${number(pro)} with Pro`, waiting && `${number(waiting)} waiting for it`, blocked && `${number(blocked)} blocked`].filter(Boolean);
  return `${count(total, 'account')}: ${rest.join(', ')}`;
}

export const accounts = {
  title: 'Accounts',
  load() {
    if (!app.server) return;
    if (app.accounts.stale) void loadAccounts();
    // How many devices a joined code has.
    if (app.overview.stale) void loadOverview();
  },
  view() {
    if (!app.server) return [pageHead('Accounts'), card(null, {}, noServer('People sign in to Jellyfesh Pro with a name and a password instead of entering a code, and you turn Pro on and off for them at once. The Pro server keeps the accounts.'))];
    const rows = rowsOfAccounts();
    const any = rows.length > 0;
    return [
      pageHead('Accounts', {
        line: any ? line(rows) : 'A name and a password instead of a code',
        actions: app.accounts.data ? [button('New Account…', { kind: 'primary', icon: 'plus', id: 'new-account', onclick: () => void newAccount() })] : [],
      }),
      ...answered(app.accounts, loadAccounts, ({ sign_up }) => [signUp(sign_up), any && filters(rows), card(null, { className: 'flush' }, h('div', { id: 'accounts-results' }, results()))], 6),
    ];
  },
};

// ---- a new one -----------------------------------------------------------------------------------

/** New Account: its name, its Pro, its devices and a note; then its name and password, once. */
export async function newAccount() {
  let made = null;
  let pro = 'good';
  const until = field('Through', h('input', { id: 'account-until', type: 'date', value: utcDay(app.now() + 365 * DAY) }), 'The last day Pro works (UTC).');
  const choose = h('div', { class: 'field' });
  const drawPro = () =>
    draw(
      choose,
      h('span', { class: 'label', id: 'account-pro-label' }, 'Jellyfesh Pro'),
      segmented(
        'account-pro',
        'Jellyfesh Pro',
        [
          ['good', 'For Good'],
          ['until', 'Until a Day'],
          ['off', 'Off'],
        ],
        pro,
        (value) => {
          pro = value;
          drawPro();
        },
      ),
      pro === 'until' && until,
      pro === 'off' && h('p', { class: 'hint' }, 'The account can sign in, and Pro waits until you turn it on or a code is added.'),
    );
  drawPro();
  await dialog({
    title: 'New Account',
    body: [
      field('Name', h('input', { id: 'account-name', type: 'text', autocomplete: 'off', autocapitalize: 'none', spellcheck: 'false' }), `${NAME_RULE} It can’t be changed later.`),
      choose,
      h(
        'div',
        { class: 'pair' },
        field('Device Limit', h('input', { id: 'account-devices', type: 'number', min: '1', max: '1000', inputmode: 'numeric', value: String(DEVICES) }), 'How many devices may be signed in at once. Empty: no limit.'),
        field('Note', h('input', { id: 'account-note', type: 'text', autocomplete: 'off' }), 'Who it is for. Only you can read it.'),
      ),
    ],
    actions: (close) => [button('Cancel', { onclick: () => close() }), button('Make the Account', { kind: 'primary', type: 'submit', id: 'add-account' })],
    work: async (form) => {
      const value = (id) => form.querySelector(`#${id}`)?.value ?? '';
      const last = pro === 'until' ? expiryOf(value('account-until')) : null;
      if (pro === 'until' && last === null) throw new Error('Choose the last day Pro works, or For Good.');
      made = await addAccount({ name: value('account-name'), pro: pro !== 'off', pro_until_ms: last, devices: limitOf(value('account-devices')), note: value('account-note').trim() });
      return made.said;
    },
  });
  if (made) await showLogin({ ...made, title: 'The New Account' });
  return made;
}

/** The language the words were last sent in. */
let language = 'en';

/** An account's name and its new password, shown this once, with the words to send: `again` when the
 * account was there already. */
export function showLogin({ title, id, name, password, again = false }) {
  const site = new URL('../', location.href).href;
  const words = h('div', { class: 'letter-box' });
  const text = () => letter(language, { name, password, site, again });
  const drawWords = () =>
    draw(
      words,
      segmented('letter', 'Language of the Words', Object.entries(LANGUAGES), language, (chosen) => {
        language = chosen;
        drawWords();
      }),
      section('letter', Object.keys(LANGUAGES).indexOf(language), h('pre', { class: 'letter', id: 'letter-text', lang: language, tabindex: '0', role: 'group', 'aria-label': 'The Words to Send' }, text())),
    );
  drawWords();
  const said = h('p', { class: 'only-heard', role: 'status' });
  const copy = button('Copy the Words to Send', {
    kind: 'primary',
    icon: 'copy',
    id: 'copy-letter',
    onclick: async () => {
      const done = await copyText(text());
      if (!done) getSelection()?.selectAllChildren(words.querySelector('.letter'));
      said.textContent = done ? 'Copied' : 'Press Ctrl+C or ⌘C to copy them';
      copy.replaceChildren(icon(done ? 'check' : 'copy'), h('span', {}, said.textContent));
      if (done) springUp(copy.firstChild);
      setTimeout(() => {
        said.textContent = '';
        copy.replaceChildren(icon('copy'), h('span', {}, 'Copy the Words to Send'));
      }, 2500);
    },
  });
  const row = (term, value, key, className) => h('div', {}, h('dt', {}, term), h('dd', {}, copyable(value, { id: key, className, label: `Copy the ${term}` })));
  return dialog({
    title,
    className: 'login-made',
    body: [
      h('dl', { class: 'login' }, row('Name', name, 'login-name', ''), row('Password', password, 'login-password', 'big')),
      notice('info', h('p', {}, 'The password is shown only now, and nobody can read it again. Jellyfesh asks the person to choose their own once they are signed in.')),
      words,
      said,
    ],
    actions: (close) => [!again && linkButton('Open Its Page', `#/accounts/${id}`, { onclick: () => close() }), copy, button('Done', { id: 'login-done', onclick: () => close() })].filter(Boolean),
  });
}
