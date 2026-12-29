// Overview: how the codes and their devices are doing, in real numbers only. Without a Pro server the
// numbers are the list's, and the way to the server comes first.

import { app, codes, loadOverview } from '../app.js';
import { bars, columns, tile } from '../charts.js';
import { count, formatExpiry, number, systemName } from '../format.js';
import { attention, byCountry, perDay } from '../model.js';
import { button, card, h, icon, linkButton, pageHead } from '../ui.js';
import { newCode } from './codes.js';
import { answered, eventList, listLine, systemBars, uses } from './parts.js';

function tiles(rows) {
  const by = (status) => rows.filter((row) => row.status === status).length;
  const others = by('expired') || by('removed') ? `${number(by('expired'))} expired, ${number(by('removed'))} removed` : null;
  const active = tile({ label: 'Active Codes', value: number(by('active')), detail: app.server ? others : null, href: '#/codes' });
  if (!app.server) {
    const soon = attention(app.list, rows, app.now()).filter((found) => found.kind === 'soon').length;
    return h('div', { class: 'tiles' }, active, tile({ label: 'Expire Within 14 Days', value: number(soon) }), tile({ label: 'Expired', value: number(by('expired')) }), tile({ label: 'Removed', value: number(by('removed')) }));
  }
  const used = app.overview.data?.used;
  const n = (key) => (used ? number(used[key] ?? 0) : '—');
  return h(
    'div',
    { class: 'tiles' },
    active,
    tile({ label: 'Signed-In Devices', value: n('active'), detail: 'With all codes', href: '#/sessions' }),
    tile({ label: 'Used in 24 Hours', value: n('day'), detail: 'Devices' }),
    tile({ label: 'Used in 7 Days', value: n('week'), detail: 'Devices' }),
  );
}

/** What the owner should look at: nothing when all is well. */
function toLookAt(rows) {
  const found = attention(app.list, rows, app.now());
  if (!found.length) return null;
  // The whole row is the way there.
  const line = (mark, text, href) => h('li', {}, h('a', { href }, h('span', { class: 'event-mark warn' }, icon(mark)), h('span', {}, text), icon('right', 'small')));
  const name = (row) => row.note || 'A code without a note';
  return card(
    'Worth a Look',
    { id: 'look', className: 'wide' },
    h(
      'ul',
      { class: 'look' },
      ...found.map((item) => {
        switch (item.kind) {
          case 'off':
            return line('alert', 'Codes aren’t checked at launch: apps keep their last answer, and no device signs in.', '#/settings');
          case 'over':
            return line('sessions', `${name(item.code)}: signed in on ${number(item.code.active)} devices, but its limit is ${number(item.code.entry.devices)}.`, `#/codes/${item.code.hash}`);
          case 'soon':
            return line('clock', `${name(item.code)}: works through ${formatExpiry(item.expires_ms)}, then expires.`, `#/codes/${item.code.hash}`);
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
      h('p', {}, 'The Pro server records each code’s sessions: the system, the place, the last use. It also makes device limits work, and signs devices out. It runs on your own free Cloudflare account, and the apps learn it from the signed list, without an update.'),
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
      { id: 'uses', className: 'wide', side: chart?.toggle, hint: 'Each time an app starts and checks its code. The last 30 days, in UTC.' },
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
      data.events.length ? eventList(data.events.slice(0, 8), { label: 'The newest events' }) : h('p', { class: 'nothing' }, 'Nothing has happened yet.'),
    ),
  );
}

export const overview = {
  title: 'Overview',
  load() {
    if (app.server && app.overview.stale) void loadOverview();
  },
  view() {
    const rows = codes();
    return [
      pageHead('Overview', { line: listLine(), actions: [button('New Code', { kind: 'primary', icon: 'plus', id: 'new-code', onclick: () => void newCode() })] }),
      !app.server && setUp(),
      tiles(rows),
      toLookAt(rows),
      app.server && answered(app.overview, loadOverview, records, 6),
    ];
  },
};

