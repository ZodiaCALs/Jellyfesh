// Overview: how the codes, the accounts and their devices are doing, in real numbers only. Without a Pro
// server the numbers are the list's, and the way to the server comes first.

import { accounts, app, codes, hasAccounts, loadAccounts, loadOverview } from '../app.js';
import { bars, columns, tile } from '../charts.js';
import { count, formatExpiry, number, systemName } from '../format.js';
import { attention, byCountry, perDay } from '../model.js';
import { button, card, h, icon, linkButton, pageHead } from '../ui.js';
import { newAccount } from './accounts.js';
import { newCode } from './codes.js';
import { answered, eventList, listLine, systemBars, uses } from './parts.js';

function tiles(rows) {
  const by = (status) => rows.filter((row) => row.status === status).length;
  const others = by('expired') || by('removed') ? `${number(by('expired'))} expired, ${number(by('removed'))} removed` : null;
  const active = tile({ label: 'Active Codes', value: number(by('active')), detail: app.server ? others : null, href: '#/codes' });
  if (!app.server) {
    const soon = attention(app.list, rows, app.now()).filter((found) => found.kind === 'soon').length;
    return h('div', { class: 'tiles', 'data-list': 'tiles', 'data-as': 'cards' }, active, tile({ label: 'Expire Within 14 Days', value: number(soon) }), tile({ label: 'Expired', value: number(by('expired')) }), tile({ label: 'Removed', value: number(by('removed')) }));
  }
  const used = app.overview.data?.used;
  const n = (key) => (used ? number(used[key] ?? 0) : '—');
  const people = app.overview.data?.accounts;
  return h(
    'div',
    { class: `tiles${people ? ' five' : ''}`, 'data-list': 'tiles', 'data-as': 'cards' },
    active,
    people && tile({ label: 'Accounts', value: number(people.total), detail: [`${number(people.pro)} with Pro`, people.waiting && `${number(people.waiting)} waiting`, people.new && `${number(people.new)} new this week`].filter(Boolean).slice(0, 2).join(', '), href: '#/accounts' }),
    tile({ label: 'Signed-In Devices', value: n('active'), detail: people ? 'Codes and accounts' : 'With all codes', href: '#/sessions' }),
    tile({ label: 'Used in 24 Hours', value: n('day'), detail: 'Devices' }),
    tile({ label: 'Used in 7 Days', value: n('week'), detail: 'Devices' }),
  );
}

/** What the owner should look at: nothing when all is well. */
function toLookAt(rows) {
  const found = attention(app.list, rows, app.now(), accounts());
  if (!found.length) return null;
  // The whole row is the way there.
  const line = (mark, text, href, onclick = null) => h('li', { 'data-move': `row:look/${mark}${href}` }, h('a', { href, onclick }, h('span', { class: 'event-mark warn' }, icon(mark)), h('span', {}, text), icon('right', 'small')));
  const name = (row) => row.note || 'A code without a note';
  return card(
    'Worth a Look',
    { id: 'look', className: 'wide' },
    h(
      'ul',
      { class: 'look', 'data-list': 'look' },
      ...found.map((item) => {
        switch (item.kind) {
          case 'off':
            return line('alert', 'Codes aren’t checked at launch: apps keep their last answer, and no device signs in.', '#/settings');
          case 'over':
            return item.account
              ? line('sessions', `The account ${item.account.name}: signed in on ${number(item.account.active)} devices, but its limit is ${number(item.account.limit)}.`, `#/accounts/${item.account.id}`)
              : line('sessions', `${name(item.code)}: signed in on ${number(item.code.active)} devices, but its limit is ${number(item.code.entry.devices)}.`, `#/codes/${item.code.hash}`);
          case 'waiting':
            return item.accounts.length === 1
              ? line('person', `The account ${item.accounts[0].name} waits for Pro: turn it on, or leave it as it is.`, `#/accounts/${item.accounts[0].id}`)
              : line('accounts', `${number(item.accounts.length)} accounts wait for Pro: turn it on for them, or leave them as they are.`, '#/accounts', () => Object.assign(app.filters.accounts, { text: '', show: 'waiting' }));
          case 'soon':
            return item.account
              ? line('clock', `The account ${item.account.name}: has Pro through ${formatExpiry(item.expires_ms)}, then it ends.`, `#/accounts/${item.account.id}`)
              : line('clock', `${name(item.code)}: works through ${formatExpiry(item.expires_ms)}, then expires.`, `#/codes/${item.code.hash}`);
          default:
            return line(
              'lock',
              item.codes.length === 1 ? `${name(item.codes[0])}: made before v0.1.1, without a lock, so no device limit can apply.` : `${count(item.codes.length, 'code')} were made before v0.1.1, without a lock, so no device limit can apply to them.`,
              item.codes.length === 1 ? `#/codes/${item.codes[0].hash}` : '#/codes',
            );
        }
      }),
    ),
  );
}

function setUp() {
  return h(
    'section',
    { class: 'card wide hero', id: 'set-up', 'aria-labelledby': 'set-up-title' },
    h('span', { class: 'empty-mark' }, icon('server')),
    h(
      'div',
      {},
      h('h2', { id: 'set-up-title' }, 'See Where Each Code Is Used'),
      h('p', {}, 'The Pro server records each code’s sessions: the system, the place, the last use. It also makes device limits work, signs devices out, and lets people sign in with an account instead of a code. It runs on your own free Cloudflare account or on your NAS, and the apps learn it from the signed list, without an update.'),
      h('div', { class: 'actions' }, linkButton('Set Up the Pro Server', '#/server', { kind: 'primary', id: 'to-server' })),
    ),
  );
}

function records(data) {
  const now = data.now_ms ?? app.now();
  const days = perDay(data.days, 30, now);
  const chart = days.some((day) => day.uses) ? columns({ id: 'overview-uses', label: 'Uses on each of the last 30 days', rows: days.map((day) => ({ day: day.day, value: day.uses, parts: day.systems.map((s) => ({ name: systemName(s.platform), value: s.uses })) })), unit: uses, redraw: app.changed }) : null;
  const places = byCountry(data.places);
  return h(
    'div',
    { class: 'cards' },
    card(
      'Uses per Day',
      { id: 'uses', className: 'wide', side: chart?.toggle, hint: `Each time an app starts and checks its code${hasAccounts() ? ' or account' : ''}. The last 30 days, in UTC.` },
      chart?.node ?? h('p', { class: 'nothing' }, 'No uses yet. They show here once a device signs in.'),
    ),
    card('Systems', { id: 'systems', hint: 'Signed-in devices' }, data.platforms.length ? systemBars(data.platforms) : h('p', { class: 'nothing' }, 'No device is signed in.')),
    card(
      'Places',
      { id: 'places', hint: 'Where signed-in devices were last used' },
      places.length ? bars({ label: 'Devices by country', of: 'Country', unit: 'Devices', rows: places }) : h('p', { class: 'nothing' }, 'No places: they are kept for 30 days after a device’s last use.'),
    ),
    card(
      'Versions',
      { id: 'versions', hint: 'Jellyfesh on signed-in devices' },
      data.versions.length ? bars({ label: 'Devices by version of Jellyfesh', of: 'Version', unit: 'Devices', rows: data.versions.map(({ app: version, active }) => ({ name: version || 'Unknown', value: active })) }) : h('p', { class: 'nothing' }, 'No device is signed in.'),
    ),
    card(
      'Recent Activity',
      { id: 'recent', className: 'wide', side: data.events.length > 0 && h('a', { class: 'btn ghost small', href: '#/activity' }, h('span', {}, 'Show All')) },
      data.events.length ? eventList(data.events.slice(0, 8), { name: 'recent', label: 'The newest events' }) : h('p', { class: 'nothing' }, 'Nothing has happened yet.'),
    ),
  );
}

export const overview = {
  title: 'Overview',
  load() {
    if (!app.server) return;
    if (app.overview.stale) void loadOverview();
    if (app.accounts.stale) void loadAccounts();
  },
  view() {
    const rows = codes();
    return [
      pageHead('Overview', {
        line: listLine(),
        // Accounts come first once the server has them: they are the easier ones to look after.
        actions: [
          button('New Code', { kind: hasAccounts() ? 'folds' : 'primary', icon: hasAccounts() ? 'codes' : 'plus', id: 'new-code', onclick: () => void newCode() }),
          hasAccounts() && button('New Account…', { kind: 'primary', icon: 'plus', id: 'new-account', onclick: () => void newAccount() }),
        ].filter(Boolean),
      }),
      !app.server && setUp(),
      tiles(rows),
      toLookAt(rows),
      app.server && answered(app.overview, loadOverview, records, 6),
    ];
  },
};

