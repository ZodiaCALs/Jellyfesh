// One account: whether it has Pro and until when, its devices and note, the code joined to it, where it
// is signed in and what happened to it, and everything the owner can do with it. What changes here holds
// at once: the Pro server has the accounts, and the signed list says nothing of them.

import { accountOf, app, blockAccount, changeAccountLimit, changeAccountNote, codeInShort, deleteAccount, expiryOf, hasAccounts, limitOf, loadAccounts, loadOne, loadOverview, newPassword, oneSessions, openOne, setPro } from '../app.js';
import { meter } from '../charts.js';
import { dayOfExpiry } from '../codes.js';
import { count, formatExpiry, formatTime } from '../format.js';
import { act, badge, button, card, dialog, emptyState, field, h, icon, linkButton, pageHead, sure, timeAgo } from '../ui.js';
import { showLogin } from './accounts.js';
import { answered, editButton, fact, historyCard, noServer, placesTaken, proBadge, sessionsCard, usesCard, whoseLink } from './parts.js';

const quiet = (text) => h('span', { class: 'quiet' }, text);

/** Whether Pro is given by the owner and works, which is what the switch says. */
const gives = (row) => row.given.pro && (row.given.until_ms === null || app.now() < row.given.until_ms);

/** What the switch's state means for this account. */
function proHint(row) {
  const code = row.code ? (row.codeWorks ? 'works' : 'over') : null;
  if (gives(row)) return `You gave it Pro ${row.given.until_ms === null ? 'for good' : `through ${formatExpiry(row.given.until_ms)}`}.${code === 'works' ? ' Its code gives it Pro too.' : ''}`;
  if (code === 'works') return 'It has Pro from its code. Turn this on to give it Pro whatever becomes of the code.';
  const ended = row.given.pro ? `The Pro you gave it ended after ${formatExpiry(row.given.until_ms)}. ` : '';
  return `${ended}${code === 'over' ? 'Its code works no more, so it has no Pro. ' : ended ? '' : 'It has no Pro. '}Turn this on to give it Pro for good, or choose its last day below.`;
}

function proSwitch(row) {
  const input = h('input', {
    type: 'checkbox',
    role: 'switch',
    id: 'account-gives-pro',
    'aria-describedby': 'account-gives-pro-hint',
    checked: gives(row),
    // Drawn again afterwards, so a change that failed goes back to what the server says.
    onchange: (event) => void act(() => setPro(row.id, event.target.checked)),
  });
  return h('div', { class: 'gives' }, h('label', { class: 'switch' }, h('span', {}, 'Give It Jellyfesh Pro'), input, h('span', { class: 'track', 'aria-hidden': 'true' })), h('p', { class: 'hint', id: 'account-gives-pro-hint' }, proHint(row)));
}

function editUntil(row) {
  return dialog({
    title: 'Pro Until a Day',
    body: field('Through', h('input', { id: 'until-day', type: 'date', value: gives(row) && row.given.until_ms !== null ? dayOfExpiry(row.given.until_ms) : '' }), 'You give it Pro through this day (UTC). Empty: for good.'),
    actions: (close) => [button('Cancel', { onclick: () => close() }), button('Save', { kind: 'primary', type: 'submit', id: 'save-until' })],
    work: (form) => setPro(row.id, true, expiryOf(form.querySelector('#until-day').value)),
  });
}

function editLimit(row) {
  return dialog({
    title: 'Change the Device Limit',
    body: field('Device Limit', h('input', { id: 'limit-count', type: 'number', min: '1', max: '1000', inputmode: 'numeric', value: row.given.limit != null ? String(row.given.limit) : '' }), 'How many devices may be signed in at once. Empty: no limit. Lowering it signs no device out: sign out the ones it no longer has room for on this page.'),
    actions: (close) => [button('Cancel', { onclick: () => close() }), button('Save Limit', { kind: 'primary', type: 'submit', id: 'save-limit' })],
    work: (form) => changeAccountLimit(row.id, limitOf(form.querySelector('#limit-count').value)),
  });
}

function editNote(row) {
  return dialog({
    title: 'Change the Note',
    body: field('Note', h('input', { id: 'note-text', type: 'text', autocomplete: 'off', value: row.note }), 'Who the account is for. Encrypted with a key only your signing key gives: the server can’t read it.'),
    actions: (close) => [button('Cancel', { onclick: () => close() }), button('Save Note', { kind: 'primary', type: 'submit', id: 'save-note' })],
    work: (form) => changeAccountNote(row.id, form.querySelector('#note-text').value.trim()),
  });
}

function facts(row, active) {
  const fromCode = row.from === 'code';
  return card(
    'Details',
    { id: 'details', className: 'wide' },
    proSwitch(row),
    h(
      'dl',
      { class: 'facts' },
      fact('Pro Through', gives(row) ? (row.given.until_ms === null ? 'For good' : `${formatExpiry(row.given.until_ms)} (UTC)`) : quiet(fromCode ? (row.until_ms === null ? 'As long as its code' : `${formatExpiry(row.until_ms)}, as its code`) : '—'), editButton('the Day Pro Ends', 'edit-until', () => void editUntil(row))),
      fact('Code', row.code ? whoseLink(row.code) : quiet('None joined')),
      // While its Pro is its code's, so is its limit.
      fact('Device Limit', row.limit != null ? `${count(row.limit, 'device')}${fromCode ? ', as its code' : ''}` : fromCode ? 'No limit, as its code' : 'No limit', editButton('Device Limit', 'edit-limit', () => void editLimit(row), fromCode)),
      fact('Signed In On', meter(active, row.limit)),
      fact('Note', row.sealed ? h('em', {}, 'Sealed with another key') : row.note || quiet('No note'), editButton('Note', 'edit-note', () => void editNote(row))),
      fact('Password', row.temporary ? 'Made here, not changed yet' : 'The person’s own'),
      fact('Made', `${formatTime(row.made_ms)}, ${row.made_by === 'owner' ? 'by you' : 'in the app'}`),
      fact('Last Use', row.last_ms ? timeAgo(row.last_ms, app.now()) : quiet('Not used yet')),
      fact('ID', h('code', { class: 'hash', title: 'What stands for the account in the server’s records.' }, row.id), null, { whole: true }),
    ),
  );
}

async function askPassword(row) {
  let made = null;
  await dialog({
    title: `A New Password for “${row.name}”?`,
    className: 'small',
    body: [
      h('p', {}, 'This page makes one and shows it once. The old password works no more from then on. Devices that are signed in stay signed in, unless you sign them out.'),
      h('label', { class: 'check' }, h('input', { id: 'password-sign-out', type: 'checkbox' }), h('span', {}, 'Sign Out Its Devices')),
    ],
    actions: (close) => [button('Cancel', { onclick: () => close() }), button('Make a New Password', { kind: 'primary', type: 'submit', id: 'make-password' })],
    work: async (form) => {
      made = await newPassword(row.id, form.querySelector('#password-sign-out').checked);
      return made.said;
    },
  });
  if (made) await showLogin({ ...made, title: 'The New Password', again: true });
}

/** "its device", "its 3 devices", or nothing. */
const itsDevices = (n) => (n === 1 ? 'its device' : `its ${n} devices`);

async function askBlock(row) {
  const devices = row.own ? ` It signs ${itsDevices(row.own)} out, which ${row.own === 1 ? 'loses' : 'lose'} Pro at the next check.` : '';
  const yes = await sure({
    title: `Block Sign-In for “${row.name}”?`,
    text: `Nobody can sign in to the account until you allow it again.${devices} Its name, its Pro and its history stay.`,
    action: 'Block Sign-In',
    // Whoever has the code can enter it without the account.
    also: row.codeWorks && { text: `Its code ${await codeInShort(row.code)} goes on working. To end that too, remove the code.`, link: 'Open the Code', href: `#/codes/${row.code}` },
  });
  if (yes) await act(() => blockAccount(row.id, true));
}

async function askDelete(row) {
  const devices = row.own ? ` ${itsDevices(row.own)[0].toUpperCase()}${itsDevices(row.own).slice(1)} ${row.own === 1 ? 'loses' : 'lose'} Pro at the next check.` : '';
  const yes = await sure({
    title: `Delete the Account “${row.name}”?`,
    text: `Its name, password, note, devices and history are deleted from the Pro server, and its Pro ends.${devices} This can’t be undone.`,
    action: 'Delete Account',
    also: row.codeWorks && { text: `Its code ${await codeInShort(row.code)} goes on working, joined to no account. To end that too, remove the code.`, link: 'Open the Code', href: `#/codes/${row.code}` },
  });
  if (yes) await act(() => deleteAccount(row.id));
}

export const account = {
  title: 'Account',
  nav: 'accounts',
  open(id) {
    openOne(id);
  },
  load() {
    if (!app.server) return;
    if (app.one.devices.stale) void loadOne();
    if (app.accounts.stale) void loadAccounts();
    if (app.overview.stale) void loadOverview();
  },
  view() {
    const back = { href: '#/accounts', text: 'Accounts' };
    const row = accountOf(app.one.hash);
    if (!app.server) return [pageHead('Account', { back }), card(null, {}, noServer('An account’s Pro, its devices and its history. The Pro server keeps them.'))];
    if (!row) {
      // Not known yet, or gone.
      if (!hasAccounts()) return [pageHead('Account', { back }), card(null, { className: 'flush' }, ...answered(app.accounts, loadAccounts, () => null, 5))];
      return [pageHead('Account', { back }), card(null, {}, emptyState('accounts', 'This Account Is Not There', 'It may have been deleted, here or by its person. Reload to ask the Pro server again.', linkButton('Show All Accounts', '#/accounts')))];
    }
    const rows = oneSessions();
    return [
      pageHead(row.name, {
        back,
        line: [h('span', {}, 'Pro: '), proBadge(row), row.blocked && badge('Sign-In Blocked', 'bad'), row.temporary && h('span', { class: 'tag', title: 'The person has not chosen a password of their own yet.' }, icon('lock', 'small'), 'First password')],
        actions: [
          button('New Password…', { icon: 'lock', id: 'new-password', onclick: () => void askPassword(row) }),
          row.blocked ? button('Allow Sign-In', { icon: 'verify', id: 'allow-sign-in', onclick: () => void act(() => blockAccount(row.id, false)) }) : button('Block Sign-In', { kind: 'danger', icon: 'block', id: 'block-sign-in', onclick: () => void askBlock(row) }),
          button('Delete Account…', { kind: 'danger', icon: 'trash', id: 'delete-account', onclick: () => void askDelete(row) }),
        ],
      }),
      h('div', { class: 'cards' }, facts(row, placesTaken(rows, row.active)), sessionsCard(row.id, rows), usesCard('account'), historyCard(row.id, 'account')),
    ];
  },
};
