// What the control panel shows about codes, accounts and sessions, worked out from the signed list and
// the Pro server's answers: no page and no network here. A session is one device signed in (or out)
// with one code or account; a refusal is a device whose limit kept it out. In the server's answers an
// account stands under its id where a code stands under its hash.

import { foldName } from './accounts.js';
import { entryStatus } from './codes.js';
import { DAY, countryName, deviceName, placeName, systemName } from './format.js';

/** What a session's state is called. */
export const SESSION_STATES = {
  active: 'Signed In',
  over: 'Over the Limit',
  locked: 'Locked Out',
  refused: 'Refused',
  signed_out: 'Signed Out',
};

/** The states that hold a place: the device is signed in now. */
export const isIn = (state) => state === 'active' || state === 'over';

/** No accounts: an older server has none. */
const NONE = { byId: new Map(), byCode: new Map() };

/** Accounts by their id, and by the code joined to them. */
export function accountIndex(rows) {
  return { byId: new Map(rows.map((row) => [row.id, row])), byCode: new Map(rows.filter((row) => row.code).map((row) => [row.code, row])) };
}

/**
 * Every session the server told, each with its code's entry or its account, and its state:
 *
 * * `signed_out`: signed out, by the owner, by the person, or by Remove Code on the device;
 * * `locked`: it showed something else before the code had its lock, so it can't check any more;
 * * `over`: signed in, but on more devices than the limit now allows (it was lowered): the ones that
 *   signed in last. The devices of an account and those of the code joined to it share one limit;
 * * `refused`: never let in, the limit was reached (`refused`), unless it signed in since;
 * * `active`: signed in.
 *
 * `codeOf` gives a code's entry in the list by its hash, and `noteOf` its note; `accounts` is an
 * accountIndex.
 */
export function sessionRows({ sessions, refused = [] }, codeOf, noteOf = () => '', accounts = NONE) {
  const rows = [];
  const places = new Map();
  const whose = (hash) => {
    const account = accounts.byId.get(hash) ?? null;
    return account ? { account, entry: null, note: account.note } : { account: null, entry: codeOf(hash) ?? null, note: noteOf(hash) ?? '' };
  };
  for (const session of sessions) {
    const of = whose(session.hash);
    let state = 'signed_out';
    if (session.state === 'active') state = of.entry?.lock && session.lock && session.lock !== of.entry.lock ? 'locked' : 'active';
    const row = { ...session, key: `${session.hash}/${session.device}`, ...of, state };
    rows.push(row);
    if (state !== 'active') continue;
    const joined = of.account ?? (accounts.byCode.get(session.hash)?.codeWorks ? accounts.byCode.get(session.hash) : null);
    const place = places.get(joined?.id ?? session.hash) ?? { limit: joined ? joined.limit : (of.entry?.devices ?? null), rows: [] };
    place.rows.push(row);
    places.set(joined?.id ?? session.hash, place);
  }
  for (const { limit, rows: active } of places.values()) {
    if (limit === null || active.length <= limit) continue;
    active.sort((a, b) => a.first_ms - b.first_ms || a.device.localeCompare(b.device));
    // A device that is signed in to an account and with its code takes one place.
    const within = new Set([...new Set(active.map((row) => row.device))].slice(0, limit));
    for (const row of active) if (!within.has(row.device)) row.state = 'over';
  }
  for (const event of refused) {
    const key = `${event.hash}/${event.device}`;
    const known = rows.findIndex((row) => row.key === key);
    if (known >= 0) {
      // Signed out, and it tried again since: what it tried last is what matters.
      if (rows[known].state !== 'signed_out' || (rows[known].signed_out_ms ?? 0) > event.at_ms) continue;
      rows.splice(known, 1);
    }
    const { hash, device, at_ms, ip, country, city } = event;
    rows.push({ hash, device, ip, country, city, ...event.detail, first_ms: null, last_ms: at_ms, signed_out_ms: null, lock: null, key, ...whose(hash), state: 'refused' });
  }
  return rows.sort((a, b) => b.last_ms - a.last_ms);
}

/** The filters of the Sessions page as it opens: everything. */
export const ALL_SESSIONS = { text: '', code: '', system: '', country: '', state: '', days: 0 };

/** The sessions `filter` leaves: `text` in the account's name, the note, the device, its place or
 * address; its code or account (`code`: a hash or an id, or `codes` or `accounts` for all of a kind),
 * system, country and state (`in`: signed in, over the limit or not); used in the last `days` days (0:
 * whenever). */
export function filterSessions(rows, filter, now) {
  const words = filter.text.trim().toLowerCase().split(/\s+/).filter(Boolean);
  const of = { codes: (row) => !row.account, accounts: (row) => !!row.account }[filter.code] ?? ((row) => !filter.code || row.hash === filter.code);
  return rows.filter((row) => {
    if (!of(row)) return false;
    if (filter.system && row.platform !== filter.system) return false;
    if (filter.country && row.country !== filter.country) return false;
    if (filter.state === 'in' ? !isIn(row.state) : filter.state && row.state !== filter.state) return false;
    if (filter.days && row.last_ms <= now - filter.days * DAY) return false;
    if (!words.length) return true;
    const text = [row.account?.name, row.note, deviceName(row), row.os, systemName(row.platform), row.app, row.ip, placeName(row), row.device].join(' ').toLowerCase();
    return words.every((word) => text.includes(word));
  });
}

/** The countries sessions are in, by name. */
export function countriesOf(rows) {
  const codes = [...new Set(rows.map((row) => row.country).filter(Boolean))];
  return codes.map((code) => ({ code, name: countryName(code) })).sort((a, b) => a.name.localeCompare(b.name));
}

/** What a session's lock says about a code without one: the lock its signed-in devices agree on
 * (`lock`), how many of them there are, and how many showed something else. */
export function locksOf(rows) {
  const locks = new Map();
  for (const row of rows) if (row.state === 'active' && row.lock) locks.set(row.lock, (locks.get(row.lock) ?? 0) + 1);
  const [first] = [...locks].sort((a, b) => b[1] - a[1]);
  if (!first) return { lock: null, agree: 0, others: 0 };
  return { lock: first[0], agree: first[1], others: [...locks.values()].reduce((n, m) => n + m, 0) - first[1] };
}

const ORDER = { active: 0, expired: 1, removed: 2 };

/** The codes of `list` as the Codes page shows them: working ones first, then the newest. The devices
 * of the account a code is joined to (`accounts`: an accountIndex) count within its limit too. */
export function codeRows(list, notes, summary, now, accounts = NONE) {
  return (list?.codes ?? [])
    .map((entry) => {
      const counts = summary.get(entry.hash);
      const status = entryStatus(entry, now);
      const account = accounts.byCode.get(entry.hash) ?? null;
      const active = (counts?.active ?? 0) + (status === 'active' ? (account?.own ?? 0) : 0);
      return {
        entry,
        hash: entry.hash,
        note: notes.get(entry.hash) ?? '',
        sealed: notes.get(entry.hash) === null,
        status,
        account,
        active,
        over: entry.devices != null && active > entry.devices,
        full: entry.devices != null && active >= entry.devices,
        last_ms: counts?.last_ms ?? null,
      };
    })
    .sort((a, b) => ORDER[a.status] - ORDER[b.status] || (b.entry.added ?? '').localeCompare(a.entry.added ?? ''));
}

/** The codes `text` and `status` leave: `text` in the note, or the hash of a whole code typed in
 * (`hash`, worked out by the page). */
export function filterCodes(rows, { text, status, hash = null }) {
  const words = text.trim().toLowerCase().split(/\s+/).filter(Boolean);
  return rows.filter((row) => (!status || row.status === status) && (hash ? row.hash === hash : words.every((word) => row.note.toLowerCase().includes(word))));
}

// ---- accounts ------------------------------------------------------------------------------------

/**
 * What an account may do now, worked out as the server does (server/pro/src/accounts.ts, rightOf): what
 * the owner gave it, and what the code joined to it gives (`entry`, as the list has it). With both it
 * has the better of each, the later end and the larger limit.
 *
 * * `pro`: whether Pro works now;
 * * `until_ms`: when it ends, or, when it doesn't work any more, when it ended; null for no end, or never;
 * * `limit`: the devices it allows, or null for any number;
 * * `from`: `owner` or `code`, whose Pro it has (`owner` with both), or null without;
 * * `codeWorks`: whether the code gives it something, so that the code's own devices count too.
 */
export function rightOf(account, entry, now) {
  const gifts = [];
  if (account.pro) gifts.push({ from: 'owner', until: account.pro_until_ms ?? null, limit: account.devices ?? null });
  if (entry && entry.removed == null) gifts.push({ from: 'code', until: entry.expires_ms ?? null, limit: entry.devices ?? null });
  const working = gifts.filter(({ until }) => until === null || now < until);
  const counted = working.length ? working : gifts;
  const best = (field) => (counted.some((gift) => gift[field] === null) ? null : Math.max(...counted.map((gift) => gift[field])));
  return {
    pro: working.length > 0,
    until_ms: counted.length ? best('until') : null,
    limit: counted.length ? best('limit') : (account.devices ?? null),
    from: working[0]?.from ?? null,
    codeWorks: working.some((gift) => gift.from === 'code'),
  };
}

/** Accounts as the pages show them: each with its note, its code's entry, what it may do, how many
 * devices take a place (its `own`, and those signed in with its code), and what it waits for. `codes`
 * are the devices signed in by code, `{hash: {active}}`. */
export function accountRows(accounts, { codeOf = () => null, notes = new Map(), codes = new Map() } = {}, now) {
  return accounts.map((account) => {
    const entry = account.code ? (codeOf(account.code) ?? null) : null;
    const right = rightOf(account, entry, now);
    const active = account.active + (right.codeWorks ? (codes.get(account.code)?.active ?? 0) : 0);
    const note = notes.get(account.id);
    return {
      ...account,
      // What the server keeps as its devices is the limit the owner gave; what holds is `limit`.
      given: { pro: account.pro, until_ms: account.pro_until_ms, limit: account.devices },
      ...right,
      entry,
      note: note ?? '',
      sealed: note === null,
      own: account.active,
      active,
      over: right.limit !== null && active > right.limit,
      waiting: !account.blocked && !right.pro && !account.code,
    };
  });
}

/** The accounts a filter shows, and what each is called. */
export const ACCOUNT_FILTERS = { '': 'All', pro: 'Has Pro', waiting: 'Waits for Pro', unused: 'Not Used for 30 Days', blocked: 'Blocked' };

/** Whether nobody used the account for 30 days: an account that was just made has its time. */
const unused = (row, now) => (row.last_ms ?? row.made_ms) <= now - 30 * DAY;

const SHOWN = { '': () => true, pro: (row) => row.pro && !row.blocked, waiting: (row) => row.waiting, unused, blocked: (row) => row.blocked };

/** The accounts `text` (in the name, the note, or the note of its code; or a whole id) and `show` (one of
 * ACCOUNT_FILTERS) leave. */
export function filterAccounts(rows, { text, show }, now, noteOf = () => '') {
  // Names are found as the server tells them apart: whatever their case and width.
  const words = foldName(text).trim().split(/\s+/).filter(Boolean);
  return rows.filter((row) => {
    if (!SHOWN[show](row, now)) return false;
    if (!words.length) return true;
    const said = foldName([row.name, row.note, row.code ? noteOf(row.code) : '', row.id].join(' '));
    return words.every((word) => said.includes(word));
  });
}

const collator = new Intl.Collator('en', { sensitivity: 'base', numeric: true });
/** Without Pro first, then what ends, then the rest. */
const rank = (row) => (row.pro ? (row.until_ms === null ? 3 : 2) : row.until_ms === null ? 0 : 1);

/** What accounts can be sorted by, and what each is called. */
export const ACCOUNT_SORTS = { made: 'Newest First', name: 'Name', last: 'Last Used First', devices: 'Most Devices First', pro: 'Without Pro First' };

const SORTS = {
  made: (a, b) => b.made_ms - a.made_ms,
  name: () => 0,
  last: (a, b) => (b.last_ms ?? 0) - (a.last_ms ?? 0),
  devices: (a, b) => b.active - a.active,
  pro: (a, b) => rank(a) - rank(b) || (a.until_ms ?? 0) - (b.until_ms ?? 0),
};

/** `rows` sorted by `by`, one of ACCOUNT_SORTS; those alike by their names. */
export function sortAccounts(rows, by) {
  return [...rows].sort((a, b) => SORTS[by](a, b) || collator.compare(a.name, b.name));
}

/** How many accounts there are, have Pro, wait for it and are blocked, as the server counts them. */
export function countAccounts(rows) {
  const n = (show) => rows.filter((row) => SHOWN[show](row, 0)).length;
  return { total: rows.length, pro: n('pro'), waiting: n('waiting'), blocked: n('blocked') };
}

// ---- what to look at -----------------------------------------------------------------------------

/** How long before its last day a code, or an account's Pro, is said to end soon. */
export const SOON = 14 * DAY;

/**
 * What the owner should look at, most pressing first: `[{kind, code?, account?, …}]`, with the kinds
 * `over` (a code or an account on more devices than it allows), `waiting` (accounts without Pro and
 * without a code, together), `soon` (it expires within 14 days), `lockless` (codes a limit can't hold
 * for, together) and `off` (the switch is off, so nothing the owner changes reaches the apps).
 */
export function attention(list, rows, now, accounts = []) {
  const found = [];
  if (list && !list.check_at_launch) found.push({ kind: 'off' });
  for (const row of rows) {
    // Over together with its account: the account says it.
    if (row.status === 'active' && row.over && !row.account?.over) found.push({ kind: 'over', code: row });
  }
  for (const row of accounts) if (!row.blocked && row.over) found.push({ kind: 'over', account: row });
  const waiting = accounts.filter((row) => row.waiting);
  if (waiting.length) found.push({ kind: 'waiting', accounts: waiting });
  for (const row of rows) {
    const left = row.entry.expires_ms == null ? Infinity : row.entry.expires_ms - now;
    if (row.status === 'active' && left <= SOON) found.push({ kind: 'soon', code: row, expires_ms: row.entry.expires_ms });
  }
  // What a code gives ends with the code, which is said above.
  for (const row of accounts) if (!row.blocked && row.from === 'owner' && row.until_ms !== null && row.until_ms - now <= SOON) found.push({ kind: 'soon', account: row, expires_ms: row.until_ms });
  const lockless = rows.filter((row) => row.status === 'active' && row.entry.lock == null);
  if (lockless.length) found.push({ kind: 'lockless', codes: lockless });
  return found;
}

/** The UTC day of `ms`. */
const utcDay = (ms) => new Date(ms).toISOString().slice(0, 10);

/**
 * The last `n` days up to `now`, each with its uses and devices from the server's `[{day, platform,
 * uses, devices}]` (days without a use are 0), of one system (`platform`) or all: `[{day, uses,
 * devices, systems: [{platform, uses, devices}]}]`.
 */
export function perDay(days, n, now, platform = '') {
  const found = new Map();
  for (const row of days) if (!platform || row.platform === platform) found.set(row.day, [...(found.get(row.day) ?? []), row]);
  return Array.from({ length: n }, (_, i) => {
    const day = utcDay(now - (n - 1 - i) * DAY);
    const systems = (found.get(day) ?? []).map(({ platform, uses, devices }) => ({ platform, uses, devices })).sort((a, b) => b.uses - a.uses);
    return { day, uses: sum(systems, 'uses'), devices: sum(systems, 'devices'), systems };
  });
}

/** The uses of `[{platform, uses}]` rows by system, the most first. */
export function bySystem(days) {
  const uses = new Map();
  for (const row of days) uses.set(row.platform, (uses.get(row.platform) ?? 0) + row.uses);
  return [...uses].map(([platform, n]) => ({ name: systemName(platform), value: n })).sort((a, b) => b.value - a.value);
}

/** Places by country, the most devices first, each with its cities; `[{name, value, detail}]`. */
export function byCountry(places) {
  const countries = new Map();
  for (const { country, city, active } of places) {
    const known = countries.get(country) ?? { name: countryName(country), value: 0, cities: [] };
    known.value += active;
    if (city) known.cities.push(city);
    countries.set(country, known);
  }
  return [...countries.values()].map(({ name, value, cities }) => ({ name, value, detail: cities.join(', ') })).sort((a, b) => b.value - a.value || a.name.localeCompare(b.name));
}

const sum = (rows, field) => rows.reduce((n, row) => n + row[field], 0);

/** What an event of the history says; `account`: it is about an account, not a code. */
export function eventText(event, formatExpiry, account = false) {
  const day = (ms) => (ms == null ? 'none' : formatExpiry(ms));
  const limit = (n) => (n == null ? 'no limit' : String(n));
  const { from, to, by } = event.detail ?? {};
  switch (event.kind) {
    case 'sign_in':
      return 'Signed in';
    case 'limit':
      return `Refused: the ${account ? 'account' : 'code'} was at its device limit`;
    case 'expired':
      return 'Refused: the code had expired';
    case 'left':
      return account ? 'Signed out on the device' : 'Signed out on the device (Remove Code)';
    case 'sign_out':
      return by === 'person' ? 'Signed out from another device' : 'Signed out by you';
    case 'added':
      return 'Code added';
    case 'expiry':
      return `${account ? 'Pro’s end' : 'Expiry'} changed: ${day(from)} → ${day(to)}`;
    case 'limit_changed':
      return `Device limit changed: ${limit(from)} → ${limit(to)}`;
    case 'removed':
      return 'Code removed';
    case 'restored':
      return 'Code restored';
    case 'note':
      return 'Note changed';
    case 'locked':
      return 'Lock added to the code';
    case 'account_made':
      return 'Account made in the app';
    case 'account_added':
      return 'Account made by you';
    case 'pro_on':
      return to == null ? 'Pro turned on' : `Pro turned on until ${formatExpiry(to)}`;
    case 'pro_off':
      return 'Pro turned off';
    case 'password':
      return by === 'person' ? 'Password changed by the person' : 'New password made by you';
    case 'blocked':
      return 'Sign-in blocked';
    case 'unblocked':
      return 'Sign-in allowed again';
    case 'code_joined':
      return 'A code joined to the account';
    default:
      return event.kind;
  }
}
