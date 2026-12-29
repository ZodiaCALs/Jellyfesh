// What several pages of the control panel show: the states of the Pro server, a code's status, the
// sessions' table, the history, and the questions before signing devices out.

import { app, codeName, entryOf, moreHistory, signOutDevice } from '../app.js';
import { bars } from '../charts.js';
import { count, deviceName, exactTime, formatExpiry, formatTime, number, placeName, shortId, systemName } from '../format.js';
import { SESSION_STATES, eventText, isIn } from '../model.js';
import { act, badge, button, emptyState, h, icon, linkButton, notice, sure, systemIcon, table, timeAgo, twoLines, waiting } from '../ui.js';

/** The dimming of what is being asked for again. */
export const asking = (answer) => (answer.loading && answer.data ? 'true' : null);

const STATUS = { active: ['Active', 'good'], expired: ['Expired', 'warn'], removed: ['Removed', 'quiet'] };

export function statusBadge(status) {
  return badge(...STATUS[status]);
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
  return emptyState('server', 'No Pro Server Yet', `${text} The Pro server records them. It runs on your own free Cloudflare account, and the Server page sets it up with you, step by step.`, linkButton('Set Up the Pro Server', '#/server', { kind: 'primary', id: 'to-server' }));
}

/**
 * What `answer` shows: `view(data)` when it came, bones while it is first asked for, and, when the
 * server didn't answer, why, with Try Again (over what it said before, when there is something).
 */
export function answered(answer, again, view, rows = 4) {
  const failed =
    answer.error &&
    notice('bad', h('strong', {}, 'The Pro server didn’t answer.'), h('p', {}, answer.error), answer.data && h('p', { class: 'hint' }, 'Below is what it said ', timeAgo(answer.at, app.now()), '.'), h('div', { class: 'actions' }, button('Try Again', { icon: 'refresh', id: 'try-again', onclick: () => void again() })));
  if (!answer.data) return failed ? [failed] : [waiting(rows)];
  return [failed, h('div', { class: 'answer', 'aria-busy': asking(answer) }, view(answer.data))];
}

/** A link to a code's page, by its note. */
export function codeLink(hash) {
  return entryOf(hash) ? h('a', { href: `#/codes/${hash}` }, codeName(hash)) : h('span', { class: 'quiet' }, 'A deleted code');
}

// ---- sessions ------------------------------------------------------------------------------------

const TONES = { active: 'good', over: 'warn', locked: 'warn', refused: 'bad', signed_out: 'quiet' };
const MEANINGS = {
  active: 'This device has Pro with the code.',
  over: 'The code’s limit is lower than the number of devices signed in, and this one signed in last. It keeps Pro until you sign it out.',
  locked: 'It showed something else than the code before the code had its lock, so it can’t check any more.',
  refused: 'The code was at its device limit, so this device was not signed in.',
  signed_out: 'This device doesn’t have Pro with the code any more.',
};

export function stateBadge(state) {
  const node = badge(SESSION_STATES[state], TONES[state]);
  node.title = MEANINGS[state];
  return node;
}

/** "Windows 11 · Jellyfesh 0.1.2". */
function systemLine(row) {
  const system = row.os || systemName(row.platform);
  return [system === deviceName(row) ? null : system, row.app ? `Jellyfesh ${row.app}` : null].filter(Boolean).join(' · ');
}

function deviceCell(row) {
  return h('span', { class: 'device', title: row.device ? `Device ${row.device}` : null }, h('span', { class: 'mark-icon' }, systemIcon(row.platform)), twoLines(deviceName(row), systemLine(row)));
}

function placeCell(row) {
  const place = placeName(row);
  if (!place && !row.ip) return h('span', { class: 'quiet', title: 'Addresses and places are kept for 30 days.' }, '—');
  return twoLines(place || 'Unknown', row.ip ? h('code', {}, row.ip) : null);
}

const whole = (ms) => (ms == null ? h('span', { class: 'quiet' }, '—') : h('time', { datetime: new Date(ms).toISOString(), title: exactTime(ms) }, formatTime(ms)));

/** Sessions, a row each; `code`: with the code they belong to. */
export function sessionTable(rows, { label, code = true }) {
  const columns = [
    { label: 'Device', className: 'main' },
    code && { label: 'Code' },
    { label: 'Place' },
    { label: 'First Sign-In' },
    { label: 'Last Use' },
    { label: 'State', className: 'state' },
    { label: 'Sign Out', heard: true, className: 'end' },
  ].filter(Boolean);
  return table({
    label,
    columns,
    className: `sessions${code ? ' with-code' : ''}`,
    rows: rows.map((row) => ({
      className: isIn(row.state) ? null : 'dim',
      cells: [
        deviceCell(row),
        code && codeLink(row.hash),
        placeCell(row),
        whole(row.first_ms),
        row.state === 'refused' ? h('span', { class: 'two' }, h('span', {}, 'Tried ', timeAgo(row.last_ms, app.now()))) : timeAgo(row.last_ms, app.now()),
        stateBadge(row.state),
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
  const yes = await sure({
    title: `Sign Out ${name}?`,
    text: `The device ${shortId(row.device)} loses Pro at its next check. Entering the code there again signs it back in while there is room.`,
    action: 'Sign Out',
  });
  if (yes) await act(() => signOutDevice(row.hash, row.device, name));
}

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
};

/** Events, newest first; `code`: each with the code it is about. */
export function eventList(events, { label, code = true }) {
  return h(
    'ul',
    { class: 'events', 'aria-label': label },
    ...events.map((event) => {
      const device = event.device ? [deviceName(event.detail ?? {}), event.detail?.os && event.detail.os !== deviceName(event.detail) ? event.detail.os : null, placeName(event)].filter(Boolean).join(' · ') : '';
      const about = [code && codeLink(event.hash), device && h('span', { title: `Device ${event.device}` }, device)].filter(Boolean);
      return h(
        'li',
        {},
        h('span', { class: `event-mark ${event.kind === 'limit' || event.kind === 'expired' ? 'warn' : ''}`.trim() }, icon(EVENT_ICONS[event.kind] ?? 'clock')),
        h('span', { class: 'two' }, h('span', { class: 'one' }, eventText(event, formatExpiry)), about.length > 0 && h('small', {}, ...about.flatMap((part, i) => (i ? [' · ', part] : [part])))),
        timeAgo(event.at_ms, app.now()),
      );
    }),
  );
}

/** The history in `answer`, `shown` rows of it, with Show More. */
export function historyOf(answer, { hash = null, label, code = true, shown, more, empty }) {
  const { events, next } = answer.data;
  if (!events.length) return h('p', { class: 'nothing' }, empty);
  const left = events.length > shown || next != null;
  return [
    eventList(events.slice(0, shown), { label, code }),
    left &&
      h(
        'div',
        { class: 'more' },
        button('Show More', {
          id: `${hash ? 'code' : 'all'}-history-more`,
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
