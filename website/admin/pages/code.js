// One code: what it is, who has it, where it is signed in and what happened to it, and everything the
// owner can do with it.

import { app, changeExpiry, changeLimit, changeNote, codeSessions, deleteCode, entryOf, expiryOf, limitOf, loadCode, loadOverview, lockCode, openCodePage, readCode, removeCode, restoreCode, signOutAll } from '../app.js';
import { columns, meter } from '../charts.js';
import { dayOfExpiry, display, entryStatus } from '../codes.js';
import { count, formatDay, formatExpiry, number, systemName } from '../format.js';
import { isIn, locksOf, perDay } from '../model.js';
import { act, button, card, copyable, dialog, emptyState, field, h, iconButton, linkButton, notice, pageHead, sure } from '../ui.js';
import { newCode } from './codes.js';
import { answered, historyOf, sessionTable, statusBadge, uses } from './parts.js';

/** The code shown on its page: its hash and its text, gone when the page is left. */
let shown = null;

/** A fact with its Edit button beside it; `whole`: over the whole line on a phone. */
function fact(term, value, edit = null, { whole = false } = {}) {
  return h('div', { class: `fact${whole ? ' whole' : ''}` }, h('dt', {}, term), h('dd', {}, h('span', { class: 'fact-value' }, value), edit));
}

const editButton = (what, id, onclick, disabled = false) => iconButton('pencil', `Edit ${what}`, { id, kind: 'ghost small', onclick, disabled });

/** The code itself: hidden until asked for, from its copy sealed in the list. */
function codeValue(entry) {
  if (entry.code == null) return h('span', { class: 'quiet' }, 'This code was added before codes were kept in the list, so it can’t be shown again.');
  if (shown?.hash === entry.hash) return copyable(display(shown.code), { id: 'shown-code', label: 'Copy the Code' });
  return button('Show Code', {
    icon: 'eye',
    kind: 'small',
    id: 'show-code',
    onclick: () =>
      void act(async () => {
        shown = { hash: entry.hash, code: await readCode(entry.hash) };
      }),
  });
}

function editExpiry(entry) {
  return dialog({
    title: 'Change the Expiry',
    body: field('Expires', h('input', { id: 'expiry-day', type: 'date', value: entry.expires_ms != null ? dayOfExpiry(entry.expires_ms) : '' }), 'The code works through this day (UTC). Empty: no expiry. Apps learn it at their next check, and never keep Pro past it.'),
    actions: (close) => [button('Cancel', { onclick: () => close() }), button('Save Expiry', { kind: 'primary', type: 'submit', id: 'save-expiry' })],
    work: (form) => changeExpiry(entry.hash, expiryOf(form.querySelector('#expiry-day').value, { allowPast: true })),
  });
}

function editLimit(entry) {
  return dialog({
    title: 'Change the Device Limit',
    body: field('Device Limit', h('input', { id: 'limit-count', type: 'number', min: '1', max: '1000', inputmode: 'numeric', value: entry.devices != null ? String(entry.devices) : '' }), 'How many devices may be signed in at once. Empty: no limit. Lowering it signs no device out: sign out the ones it no longer has room for on the code’s page.'),
    actions: (close) => [button('Cancel', { onclick: () => close() }), button('Save Limit', { kind: 'primary', type: 'submit', id: 'save-limit' })],
    work: (form) => changeLimit(entry.hash, limitOf(form.querySelector('#limit-count').value)),
  });
}

function editNote(entry) {
  return dialog({
    title: 'Change the Note',
    body: field('Note', h('input', { id: 'note-text', type: 'text', autocomplete: 'off', value: app.notes.get(entry.hash) ?? '' }), 'Who the code is for. Encrypted with a key only your signing key gives; apps never read it.'),
    actions: (close) => [button('Cancel', { onclick: () => close() }), button('Save Note', { kind: 'primary', type: 'submit', id: 'save-note' })],
    work: (form) => changeNote(entry.hash, form.querySelector('#note-text').value.trim()),
  });
}

function facts(entry, active) {
  const note = app.notes.get(entry.hash);
  return card(
    'Details',
    { id: 'details', className: 'wide' },
    h(
      'dl',
      { class: 'facts' },
      fact('Code', codeValue(entry), null, { whole: true }),
      fact('Note', note === null ? h('em', {}, 'Sealed with another key') : note || h('span', { class: 'quiet' }, 'No note'), editButton('Note', 'edit-note', () => void editNote(entry), note === null)),
      fact('Expires', entry.expires_ms != null ? `After ${formatExpiry(entry.expires_ms)} (UTC)` : 'Never', editButton('Expiry', 'edit-expiry', () => void editExpiry(entry))),
      fact(
        'Device Limit',
        entry.lock == null ? h('span', { class: 'quiet' }, 'Can’t apply: the code has no lock') : entry.devices != null ? count(entry.devices, 'device') : 'No limit',
        editButton('Device Limit', 'edit-limit', () => void editLimit(entry), entry.lock == null),
      ),
      fact('Signed In On', !app.server ? h('span', { class: 'quiet' }, 'No Pro server') : active == null ? '—' : meter(active, entry.devices ?? null)),
      fact('Added', entry.added ? formatDay(entry.added) : '—'),
      fact('Fingerprint', h('code', { class: 'hash', title: 'The code’s hash: what the public list holds in place of the code.' }, entry.hash), null, { whole: true }),
    ),
  );
}

/** A code made before v0.1.1 has no lock: what that means, and the ways to one. */
function lockCard(entry, rows) {
  const { lock, agree, others } = locksOf(rows);
  const replace = () => {
    const note = app.notes.get(entry.hash) ?? '';
    return newCode({
      title: 'Make a Replacement',
      hint: 'A new code with the same note and expiry, and a lock from the start. The old code goes on working until you remove it.',
      note,
      expires: entry.expires_ms != null && entry.expires_ms > app.now() ? dayOfExpiry(entry.expires_ms) : '',
      after: 'Once its holder has entered it, remove the old code.',
    });
  };
  return card(
    'This Code Has No Lock',
    { id: 'lock', className: 'wide', hint: 'It was made before v0.1.1. It works, and devices sign in with it, but the Pro server can’t tell its holder from someone who only read the public list. So a device limit can’t apply to it, until it has a lock.' },
    h(
      'ul',
      { class: 'ways' },
      h('li', {}, h('div', {}, h('strong', {}, 'You still have the code'), h('p', {}, 'Paste it once. Its holder keeps using it and notices nothing.')), button('Add the Lock…', { kind: 'primary', id: 'add-lock', onclick: () => void addLock(entry) })),
      lock &&
        h(
          'li',
          {},
          h('div', {}, h('strong', {}, 'You know the devices below'), h('p', {}, others ? `${count(agree, 'device')} showed the same code, and ${number(others)} something else. If the ${number(agree)} are the holder’s, lock the code to them.` : `${agree === 1 ? 'The device' : `All ${number(agree)} devices`} signed in with it showed the same code. If ${agree === 1 ? 'it is' : 'they are'} the holder’s, lock the code to ${agree === 1 ? 'it' : 'them'}.`)),
          button('Lock to These Devices…', { id: 'lock-devices', onclick: () => void lockToDevices(entry, lock, agree, others) }),
        ),
      h('li', {}, h('div', {}, h('strong', {}, 'Neither'), h('p', {}, 'Make a new code and send it to the holder.')), button('Make a Replacement…', { id: 'replace', onclick: () => void replace() })),
    ),
  );
}

function addLock(entry) {
  return dialog({
    title: 'Add the Lock',
    body: field('Code', h('input', { id: 'lock-code', type: 'text', autocomplete: 'off', spellcheck: 'false', placeholder: 'XXXXX-XXXXX-XXXXX-XXXXX' }), 'The code itself, as you gave it to its holder. The page checks that it is this one, then lists its lock and a sealed copy, so you can show it again.'),
    actions: (close) => [button('Cancel', { onclick: () => close() }), button('Add the Lock', { kind: 'primary', type: 'submit', id: 'save-lock' })],
    work: (form) => lockCode(entry.hash, { typed: form.querySelector('#lock-code').value }),
  });
}

async function lockToDevices(entry, lock, agree, others) {
  const yes = await sure({
    title: `Lock This Code to ${count(agree, 'Device')}?`,
    text: `Only do this if you know that ${agree === 1 ? 'the device is' : 'these devices are'} the holder’s: whoever has another code with this fingerprint is shut out from then on.${others ? ` ${count(others, 'device')} that showed something else will be signed out.` : ''} You can still paste the code later to put the lock right.`,
    action: 'Lock the Code',
    danger: false,
  });
  if (yes) await act(() => lockCode(entry.hash, { lock }));
}

function sessionsCard(entry, rows) {
  const signedIn = rows.filter((row) => isIn(row.state)).length;
  const out = rows.length - signedIn;
  return card(
    'Sessions',
    {
      id: 'sessions',
      className: 'wide flush',
      side: signedIn > 1 && button('Sign Out All…', { kind: 'danger small', id: 'sign-out-all', onclick: () => void askSignOutAll(entry, signedIn) }),
      hint: app.code.devices.data ? (rows.length ? `${number(signedIn)} signed in${out ? `, ${number(out)} not` : ''}` : null) : null,
    },
    ...answered(
      app.code.devices,
      loadCode,
      () => (rows.length ? sessionTable(rows, { label: 'Sessions of this code', code: false }) : h('p', { class: 'nothing' }, 'No device has signed in with this code.')),
      3,
    ),
  );
}

async function askSignOutAll(entry, signedIn) {
  const yes = await sure({ title: `Sign Out All ${number(signedIn)} Devices?`, text: 'Each loses Pro at its next check. Whoever has the code can enter it again and sign in while there is room. To stop the code itself, remove it.', action: 'Sign Out All' });
  if (yes) await act(() => signOutAll(entry.hash));
}

function usesCard() {
  const { activity } = app.code;
  if (!activity.data) return null;
  const days = perDay(activity.data.days, 30, activity.data.now_ms);
  if (!days.some((day) => day.uses)) return null;
  const chart = columns({ id: 'code-uses', label: 'Uses of this code on each of the last 30 days', rows: days.map((day) => ({ day: day.day, value: day.uses, parts: day.systems.map((s) => ({ name: systemName(s.platform), value: s.uses })) })), unit: uses, redraw: app.changed });
  return card('Uses per Day', { id: 'uses', className: 'wide', side: chart.toggle, hint: 'Each time an app starts and checks the code. The last 30 days, in UTC.' }, chart.node);
}

function historyCard(entry) {
  const { history } = app.code;
  // One word about a server that doesn't answer is enough: the sessions say it.
  if (!history.data) return null;
  return card(
    'History',
    { id: 'history', className: 'wide', hint: 'Kept for 90 days; addresses and places for 30.' },
    h('div', { 'aria-busy': history.loading ? 'true' : null }, historyOf(history, { hash: entry.hash, label: 'What happened to this code', code: false, shown: app.shown.codeHistory, more: () => (app.shown.codeHistory += 30), empty: 'Nothing has happened to this code yet.' })),
  );
}

async function askRemove(hash) {
  const note = app.notes.get(hash);
  const yes = await sure({ title: note ? `Remove the Code for ${note}?` : 'Remove This Code?', text: 'Apps that check at launch turn Pro off for it. It stays in the list as removed, so you can restore it.', action: 'Remove Code' });
  if (yes) await act(() => removeCode(hash));
}

async function askDelete(hash) {
  const yes = await sure({ title: 'Delete This Code for Good?', text: 'It leaves the list with its note and the copy of the code, and the Pro server forgets its devices and history. This can’t be undone.', action: 'Delete for Good' });
  if (yes) await act(() => deleteCode(hash));
}

export const code = {
  title: 'Code',
  nav: 'codes',
  open(hash) {
    openCodePage(hash);
    shown = null;
  },
  load() {
    if (!entryOf(app.code.hash)) return;
    if (app.server && app.code.devices.stale) void loadCode();
    if (app.server && app.overview.stale) void loadOverview();
  },
  view() {
    const entry = entryOf(app.code.hash);
    const back = { href: '#/codes', text: 'Codes' };
    if (!entry) {
      return [pageHead('Code', { back }), card(null, {}, emptyState('codes', 'This Code Is Not Listed', 'It may have been deleted, or the list was read before it was added. Reload to read the list again.', linkButton('Show All Codes', '#/codes')))];
    }
    const status = entryStatus(entry, app.now());
    const note = app.notes.get(entry.hash);
    const rows = codeSessions();
    const active = app.code.devices.data ? rows.filter((row) => isIn(row.state)).length : (app.overview.data?.codes.find((row) => row.hash === entry.hash)?.active ?? null);
    const actions =
      status === 'removed'
        ? [button('Restore Code', { icon: 'refresh', id: 'restore-code', onclick: () => void act(() => restoreCode(entry.hash)) }), button('Delete for Good…', { kind: 'danger', icon: 'trash', id: 'delete-code', onclick: () => void askDelete(entry.hash) })]
        : [button('Remove Code…', { kind: 'danger', icon: 'trash', id: 'remove-code', onclick: () => void askRemove(entry.hash) })];
    return [
      pageHead(note ? `Code for ${note}` : 'Code Without a Note', { back, line: [statusBadge(status), status === 'removed' ? h('span', {}, ` on ${formatDay(entry.removed)}`) : null], actions }),
      status === 'expired' && notice('warn', h('p', {}, `The code expired after ${formatExpiry(entry.expires_ms)}. Change the expiry to bring it back.`)),
      h('div', { class: 'cards' }, facts(entry, active), status === 'active' && entry.lock == null && lockCard(entry, rows), app.server ? sessionsCard(entry, rows) : card('Sessions', { id: 'sessions', className: 'wide' }, h('p', { class: 'nothing' }, 'No Pro server: devices aren’t signed in, so there are none to show. ', h('a', { href: '#/server' }, 'Set Up the Pro Server'))), usesCard(), historyCard(entry)),
    ];
  },
};
