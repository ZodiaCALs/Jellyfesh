// Activity: how much codes and accounts are used, day by day, and what happened: of all of them or one,
// on one system or all, over 7, 30 or 90 days.

import { app, hasAccounts, loadAccounts, loadActivity, loadHistory } from '../app.js';
import { bars, columns } from '../charts.js';
import { SYSTEMS, count, number, systemName } from '../format.js';
import { bySystem, perDay } from '../model.js';
import { card, h, pageHead, section, segmented, select } from '../ui.js';
import { answered, devices, historyOf, noServer, uses, whoseLabel, whoseOptions } from './parts.js';

/** How far back the charts can look, in days. */
const PERIODS = [7, 30, 90];

function set(name, value) {
  app.filters.activity[name] = value;
  if (name === 'code') {
    void loadActivity();
    void loadHistory();
  }
  app.changed();
}

function filters() {
  const { days, system, code } = app.filters.activity;
  return h(
    'div',
    { class: 'filters', role: 'group', 'aria-label': 'Filters' },
    segmented('activity-days', 'Period', PERIODS.map((n) => [n, `${n} Days`]), days, (value) => set('days', value)),
    h(
      'div',
      { class: 'selects' },
      select('activity-code', whoseLabel(), whoseOptions(hasAccounts() ? 'Codes and Accounts' : 'All Codes'), code, (value) => set('code', value)),
      select('activity-system', 'System', [['', 'All Systems'], ...Object.entries(SYSTEMS)], system, (value) => set('system', value)),
    ),
  );
}

function charts({ days, now_ms }) {
  const filter = app.filters.activity;
  const rows = perDay(days, filter.days, now_ms, filter.system);
  const used = rows.reduce((n, row) => n + row.uses, 0);
  if (!used) return card('Uses per Day', { id: 'uses', className: 'wide' }, h('p', { class: 'nothing' }, `No uses in these ${filter.days} days.`));
  const of = (field) => rows.map((row) => ({ day: row.day, value: row[field], parts: filter.system ? [] : row.systems.map((s) => ({ name: systemName(s.platform), value: s[field] })) }));
  const byUses = columns({ id: 'activity-uses', label: `Uses on each of the last ${filter.days} days`, rows: of('uses'), unit: uses, redraw: app.changed });
  const byDevices = columns({ id: 'activity-devices', label: `Devices on each of the last ${filter.days} days`, rows: of('devices'), unit: devices, redraw: app.changed });
  const busy = rows.filter((row) => row.uses).length;
  const systems = bySystem(rows.flatMap((row) => row.systems));
  const cards = h(
    'div',
    { class: 'cards' },
    card('Uses per Day', { id: 'uses', className: 'wide', side: byUses.toggle, hint: `${count(used, 'use')} on ${number(busy)} of ${number(rows.length)} days (UTC): each time an app starts and checks its code${hasAccounts() ? ' or account' : ''}` }, byUses.node),
    card('Devices per Day', { id: 'devices', className: systems.length > 1 ? 'two-thirds' : 'wide', side: byDevices.toggle, hint: 'Each device counts once a day' }, byDevices.node),
    systems.length > 1 && card('Uses by System', { id: 'systems', hint: `The last ${filter.days} days` }, bars({ label: 'Uses by system', of: 'System', unit: 'Uses', rows: systems })),
  );
  return section('period', PERIODS.indexOf(filter.days), cards);
}

export const activity = {
  title: 'Activity',
  load() {
    if (!app.server) return;
    if (app.activity.stale) void loadActivity();
    if (app.history.stale) void loadHistory();
    // Whose it is.
    if (app.accounts.stale) void loadAccounts();
  },
  view() {
    if (!app.server) return [pageHead('Activity'), card(null, {}, noServer('How often each code and account is used, day by day, and everything that happened: sign-ins, refusals, sign-outs and your changes. The Pro server records it.'))];
    const hash = app.filters.activity.code || null;
    return [
      pageHead('Activity', { line: `How much the codes${hasAccounts() ? ' and accounts' : ''} are used, and what happened` }),
      filters(),
      ...answered(app.activity, loadActivity, charts, 6),
      !app.activity.error &&
        card(
          'History',
          { id: 'history', className: 'gap', hint: 'Sign-ins, refusals, sign-outs and your changes. Kept for 90 days; addresses and places for 30.' },
          ...answered(app.history, loadHistory, () => historyOf(app.history, { hash, label: 'What happened', shown: app.shown.history, more: () => (app.shown.history += 30), empty: 'Nothing has happened yet.' })),
        ),
    ];
  },
};
