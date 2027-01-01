// What several pages of the control panel show: the states of the Pro server, a code's status and an
// account's Pro, the sessions' table, the history, the cards that the page of a code and that of an
// account share, and the questions before signing devices out.

import { accountOf, accountWith, accounts, app, codeName, codes, entryOf, hasAccounts, loadOne, moreHistory, signOutAll, signOutDevice } from '../app.js';
import { bars, columns } from '../charts.js';
import { count, deviceName, exactTime, formatExpiry, formatTime, number, placeName, shortId, systemName } from '../format.js';
import { SESSION_STATES, SOON, eventText, isIn, perDay } from '../model.js';
import { act, badge, breakable, button, card, emptyState, h, icon, iconButton, linkButton, notice, parts, sure, systemIcon, table, timeAgo, twoLines, waiting } from '../ui.js';

/** The dimming of what is being asked for again. */
export const asking = (answer) => (answer.loading && answer.data ? 'true' : null);

const STATUS = { active: ['Active', 'good'], expired: ['Expired', 'warn'], removed: ['Removed', 'quiet'] };

export function statusBadge(status, hash = 'code') {
  return badge(...STATUS[status], hash);
}

/** Whether an account has Pro, until when, and whether it comes from its code. */
export function proBadge(row) {
  if (!row.pro) return badge(row.until_ms === null ? 'Off' : `Ended ${formatExpiry(row.until_ms)}`, row.until_ms === null ? 'quiet' : 'warn', row.id);
  if (row.from === 'code') return badge('From a Code', 'good', row.id);
  return row.until_ms === null ? badge('On', 'good', row.id) : badge(`On until ${formatExpiry(row.until_ms)}`, row.until_ms - app.now() <= SOON ? 'warn' : 'good', row.id);
}

/** "3 codes and 1 removed · list version 14, published 26 Dec 2026, 18:02". */
export function listLine() {
  if (!app.list) return 'No list yet: adding the first code makes it.';
  const listed = app.list.codes.filter((c) => c.removed == null).length;
  const removed = app.list.codes.length - listed;
  return `${count(listed, 'code')}${removed ? ` and ${number(removed)} removed` : ''} · list version ${app.list.version}, published ${formatTime(app.list.updated_ms)}`;
}

/** Before the server is set up: what it would show here, and the way to it. */
export function noServer(text) {
  return emptyState('server', 'No Pro Server Yet', `${text} It runs on your own free Cloudflare account, or on your NAS, and the Server page sets it up with you, step by step.`, linkButton('Set Up the Pro Server', '#/server', { kind: 'primary', id: 'to-server' }));
}

/**
 * What `answer` shows: `view(data)` when it came, bones while it is first asked for, and, when the
 * server didn't answer, why, with Try Again (over what it said before, when there is something).
 */
export function answered(answer, again, view, rows = 4) {
  const failed =
    answer.error &&
    notice('bad', h('strong', {}, answer.old ? 'This Pro server can’t do this yet.' : 'The Pro server didn’t answer.'), h('p', {}, answer.error), answer.data && h('p', { class: 'hint' }, 'Below is what it said ', timeAgo(answer.at, app.now()), '.'), h('div', { class: 'actions' }, button('Try Again', { icon: 'refresh', id: 'try-again', onclick: () => void again() }), answer.old && linkButton('Open the Server Page', '#/server')));
  if (!answer.data) return failed ? [failed] : [waiting(rows)];
  return [failed, h('div', { class: 'answer', 'aria-busy': asking(answer) }, view(answer.data))];
}

// ---- codes and accounts ----------------------------------------------------------------------------

/** The way to the page of a code or an account, by what it is called. */
export function whoseLink(hash) {
  const account = accountOf(hash);
  if (account) return h('a', { class: 'whose', href: `#/accounts/${hash}` }, icon('person', 'small'), h('span', { class: 'only-heard' }, 'Account '), h('span', {}, breakable(account.name)));
  if (entryOf(hash)) return h('a', { class: 'whose', href: `#/codes/${hash}` }, hasAccounts() && [icon('codes', 'small'), h('span', { class: 'only-heard' }, 'Code ')], h('span', {}, codeName(hash)));
  // An account's name comes with the accounts.
  return h('span', { class: 'quiet' }, hasAccounts() === null && app.accounts.loading ? '…' : 'A deleted code');
}

/** What the filter of Sessions and Activity is called, and the one of a table's column. */
export const whoseLabel = () => (hasAccounts() ? 'Code or Account' : 'Code');

const codeOption = (row) => [row.hash, row.note || `No note, added ${row.entry.added ?? 'earlier'}`];

/** The filter by code or account: everything (`all`), what else `more` offers, then each of those that
 * `of` leaves, by its name. */
export function whoseOptions(all, { more = [], of = () => true } = {}) {
  const listed = codes().filter((row) => of(row.hash)).map(codeOption);
  const named = accounts()
    .filter((row) => of(row.id))
    .map((row) => [row.id, row.name]);
  if (!hasAccounts()) return [['', all], ...listed];
  return [['', all], ...more, listed.length > 0 && { group: 'Codes', options: listed }, named.length > 0 && { group: 'Accounts', options: named.sort((a, b) => a[1].localeCompare(b[1])) }].filter(Boolean);
}

// ---- sessions ------------------------------------------------------------------------------------

const TONES = { active: 'good', over: 'warn', locked: 'warn', refused: 'bad', signed_out: 'quiet' };
const MEANINGS = {
  active: { code: 'This device has Pro with the code.', account: 'This device is signed in to the account.' },
  over: {
    code: 'The code’s limit is lower than the number of devices signed in, and this one signed in last. It keeps Pro until you sign it out.',
    account: 'The account’s limit is lower than the number of devices signed in, and this one signed in last. It stays signed in until you sign it out.',
  },
  locked: { code: 'It showed something else than the code before the code had its lock, so it can’t check any more.' },
  refused: {
    code: 'The code was at its device limit when this device last tried, so it was not signed in.',
    account: 'The account was at its device limit when this device last tried, so it was not signed in.',
  },
  signed_out: { code: 'This device doesn’t have Pro with the code any more.', account: 'This device is not signed in to the account any more.' },
};

function stateBadge(row) {
  const node = badge(SESSION_STATES[row.state], TONES[row.state], row.key);
  node.title = MEANINGS[row.state][row.account ? 'account' : 'code'] ?? '';
  return node;
}

/** "Windows 11 · Jellyfesh 0.1.2". */
function systemLine(row) {
  const system = row.os || systemName(row.platform);
  return parts(system === deviceName(row) ? null : system, row.app ? `Jellyfesh ${row.app}` : null);
}

function deviceCell(row) {
  return h('span', { class: 'device', title: row.device ? `Device ${row.device}` : null }, h('span', { class: 'mark-icon' }, systemIcon(row.platform)), twoLines(deviceName(row), systemLine(row)));
}

function placeCell(row) {
  const place = placeName(row);
  if (!place && !row.ip) return h('span', { class: 'quiet', title: 'Addresses and places are kept for 30 days.' }, '—');
  return twoLines(place || 'Unknown', row.ip ? h('code', {}, row.ip) : null);
}

/** A day, with the whole time to hover (`of`: what it is the time of). */
export const dayOf = (ms, of = '') => h('time', { datetime: new Date(ms).toISOString(), title: `${of}${exactTime(ms)}` }, new Date(ms).toLocaleDateString('en-GB', { dateStyle: 'medium' }));

/** Sessions, a row each; `whose`: with the code or account they belong to. */
export function sessionTable(rows, { name = 'sessions', label, whose = true }) {
  const columns = [
    { label: 'Device', className: 'main' },
    whose && { label: whoseLabel() },
    { label: 'Place' },
    { label: 'Last Use' },
    { label: 'State', className: 'state' },
    { label: 'Sign Out', heard: true, className: 'end' },
  ].filter(Boolean);
  return table({
    name,
    label,
    columns,
    className: `sessions${whose ? ' with-code' : ''}`,
    rows: rows.map((row) => ({
      key: row.key,
      className: isIn(row.state) ? null : 'dim',
      cells: [
        deviceCell(row),
        whose && whoseLink(row.hash),
        placeCell(row),
        h('span', { class: 'two' }, timeAgo(row.last_ms, app.now()), row.first_ms != null && h('small', {}, 'Since ', dayOf(row.first_ms, 'First sign-in: '))),
        stateBadge(row),
        ['active', 'over', 'locked'].includes(row.state)
          ? button('Sign Out', { kind: 'danger small', id: `out-${row.hash.slice(0, 12)}-${row.device}`, label: `Sign Out ${deviceName(row)}, ${shortId(row.device)}`, onclick: () => void askSignOut(row) })
          : row.state === 'signed_out'
            ? h('span', { class: 'quiet small-text' }, timeAgo(row.signed_out_ms, app.now()))
            : null,
      ].filter((cell) => cell !== false),
    })),
  });
}

async function askSignOut(row) {
  const name = deviceName(row);
  const again = row.account ? 'Signing in there again with the name and the password' : 'Entering the code there again';
  const yes = await sure({
    title: `Sign Out ${name}?`,
    text: `The device ${shortId(row.device)} loses Pro at its next check. ${again} signs it back in while there is room.`,
    action: 'Sign Out',
  });
  if (yes) await act(() => signOutDevice(row.hash, row.device, name));
}

/** The sessions of the open code or account (`hash`), with Sign Out for each and for all of them. */
export function sessionsCard(hash, rows) {
  const account = !!accountOf(hash);
  const what = account ? 'account' : 'code';
  const signedIn = rows.filter((row) => isIn(row.state)).length;
  const own = rows.filter((row) => row.hash === hash && isIn(row.state)).length;
  const out = rows.length - signedIn;
  // With what it is joined to, a row says whose it is.
  const both = new Set(rows.map((row) => row.hash)).size > 1;
  const other = account ? accountOf(hash).code : accountWith(hash)?.id;
  return card(
    'Sessions',
    {
      id: 'sessions',
      className: 'wide flush',
      side: own > 1 && button('Sign Out All…', { kind: 'danger small', id: 'sign-out-all', onclick: () => void askSignOutAll(hash, own) }),
      hint: app.one.devices.data && rows.length ? `${number(signedIn)} signed in${out ? `, ${number(out)} not` : ''}${both ? `, with the ${what} and with the ${account ? 'code joined to it' : 'account it is joined to'}` : ''}` : null,
    },
    ...answered(
      app.one.devices,
      loadOne,
      () => (rows.length ? sessionTable(rows, { name: `sessions-${hash}`, label: `Sessions of this ${what}`, whose: both }) : h('p', { class: 'nothing' }, `No device has signed in ${account ? 'to this account' : 'with this code'}${other ? `, nor with the ${account ? 'code' : 'account'} it is joined to` : ''}.`)),
      3,
    ),
  );
}

async function askSignOutAll(hash, signedIn) {
  const again = accountOf(hash) ? 'Whoever knows the name and the password can sign in again. To stop that too, make a new password or block sign-in.' : 'Whoever has the code can enter it again and sign in while there is room. To stop the code itself, remove it.';
  const yes = await sure({ title: `Sign Out All ${number(signedIn)} Devices?`, text: `Each loses Pro at its next check. ${again}`, action: 'Sign Out All' });
  if (yes) await act(() => signOutAll(hash));
}

/** How many devices take a place of the open code or account: from its sessions once they are there. */
export function placesTaken(rows, otherwise) {
  return app.one.devices.data ? new Set(rows.filter((row) => isIn(row.state)).map((row) => row.device)).size : otherwise;
}

/** The open code's or account's uses on each of the last 30 days; nothing without one. */
export function usesCard(what) {
  const { activity } = app.one;
  if (!activity.data) return null;
  const days = perDay(activity.data.days, 30, activity.data.now_ms);
  if (!days.some((day) => day.uses)) return null;
  const chart = columns({ id: `${what}-uses`, label: `Uses of this ${what} on each of the last 30 days`, rows: days.map((day) => ({ day: day.day, value: day.uses, parts: day.systems.map((s) => ({ name: systemName(s.platform), value: s.uses })) })), unit: uses, redraw: app.changed });
  return card('Uses per Day', { id: 'uses', className: 'wide', side: chart.toggle, hint: `Each time an app starts and checks the ${what}. The last 30 days, in UTC.` }, chart.node);
}

/** What happened to the open code or account (`hash`). */
export function historyCard(hash, what) {
  const { history } = app.one;
  // One word about a server that doesn't answer is enough: the sessions say it.
  if (!history.data) return null;
  return card(
    'History',
    { id: 'history', className: 'wide', hint: 'Kept for 90 days; addresses and places for 30.' },
    h('div', { 'aria-busy': history.loading ? 'true' : null }, historyOf(history, { hash, label: `What happened to this ${what}`, whose: false, shown: app.shown.oneHistory, more: () => (app.shown.oneHistory += 30), empty: `Nothing has happened to this ${what} yet.` })),
  );
}

// ---- facts ---------------------------------------------------------------------------------------

/** A fact with its Edit button beside it; `whole`: over the whole line on a phone. */
export function fact(term, value, edit = null, { whole = false } = {}) {
  return h('div', { class: `fact${whole ? ' whole' : ''}` }, h('dt', {}, term), h('dd', {}, h('span', { class: 'fact-value' }, value), edit));
}

export const editButton = (what, id, onclick, disabled = false) => iconButton('pencil', `Edit ${what}`, { id, kind: 'ghost small', onclick, disabled });

// ---- history -------------------------------------------------------------------------------------

const EVENT_ICONS = {
  sign_in: 'check',
  limit: 'alert',
  expired: 'alert',
  left: 'out',
  sign_out: 'out',
  added: 'plus',
  expiry: 'clock',
  limit_changed: 'sessions',
  removed: 'trash',
  restored: 'refresh',
  note: 'pencil',
  locked: 'lock',
  account_made: 'person',
  account_added: 'person',
  pro_on: 'verify',
  pro_off: 'block',
  password: 'lock',
  blocked: 'block',
  unblocked: 'verify',
  code_joined: 'codes',
};

/** Events, newest first; `whose`: each with the code or account it is about. `name`: this list's own. */
export function eventList(events, { name, label, whose = true }) {
  return h(
    'ul',
    { class: 'events', 'aria-label': label, 'data-list': name },
    ...events.map((event) => {
      const device = event.detail ?? {};
      const about = [whose && whoseLink(event.hash), event.kind === 'code_joined' && event.detail?.code && whoseLink(event.detail.code), ...(event.device && device.platform ? [h('span', { title: `Device ${event.device}` }, deviceName(device)), device.os === deviceName(device) ? null : device.os] : []), placeName(event)].filter(Boolean);
      return h(
        'li',
        { 'data-move': `row:${name}/${event.id}` },
        h('span', { class: `event-mark ${event.kind === 'limit' || event.kind === 'expired' ? 'warn' : ''}`.trim() }, icon(EVENT_ICONS[event.kind] ?? 'clock')),
        h('span', { class: 'two' }, h('span', { class: 'one' }, eventText(event, formatExpiry, !!accountOf(event.hash))), about.length > 0 && h('small', {}, parts(about))),
        timeAgo(event.at_ms, app.now()),
      );
    }),
  );
}

/** The history in `answer`, `shown` rows of it, with Show More. */
export function historyOf(answer, { hash = null, label, whose = true, shown, more, empty }) {
  const { events, next } = answer.data;
  if (!events.length) return h('p', { class: 'nothing' }, empty);
  const left = events.length > shown || next != null;
  return [
    eventList(events.slice(0, shown), { name: `history-${hash ?? 'all'}`, label, whose }),
    left &&
      h(
        'div',
        { class: 'more' },
        button('Show More', {
          id: `${hash ? 'one' : 'all'}-history-more`,
          onclick: () => {
            more();
            if (shown + 30 > events.length && next != null) void moreHistory(answer, hash);
            else app.changed();
          },
        }),
      ),
  ];
}

// ---- rankings ------------------------------------------------------------------------------------

/** Devices by system, each with its icon. */
export function systemBars(platforms) {
  return bars({ label: 'Devices by system', of: 'System', unit: 'Devices', rows: platforms.map(({ platform, active }) => ({ name: systemName(platform), value: active, mark: systemIcon(platform) })) });
}

/** "3 uses", and the column's own name (null). */
export const uses = (n) => (n === null ? 'Uses' : count(n, 'use'));
export const devices = (n) => (n === null ? 'Devices' : count(n, 'device'));
