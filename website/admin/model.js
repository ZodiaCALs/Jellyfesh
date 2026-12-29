// What the control panel shows about codes and sessions, worked out from the signed list and the Pro
// server's answers: no page and no network here. A session is one device signed in (or out) with one
// code; a refusal is a device the code's limit kept out.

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

/** The states that hold a place: the device has Pro now. */
export const isIn = (state) => state === 'active' || state === 'over';

/**
 * Every session the server told, each with its code's entry and its state:
 *
 * * `signed_out`: signed out, by the owner or by Remove Code on the device;
 * * `locked`: it showed something else before the code had its lock, so it can't check any more;
 * * `over`: signed in, but the code is on more devices than its limit now allows (it was lowered):
 *   the ones that signed in last;
 * * `refused`: never let in, the code was full (`refused`), unless it signed in since;
 * * `active`: signed in.
 *
 * `codeOf` gives a code's entry in the list by its hash, and `noteOf` its note.
 */
export function sessionRows({ sessions, refused = [] }, codeOf, noteOf = () => '') {
  const rows = [];
  const byCode = new Map();
  for (const session of sessions) {
    const entry = codeOf(session.hash) ?? null;
    let state = 'signed_out';
    if (session.state === 'active') state = entry?.lock && session.lock && session.lock !== entry.lock ? 'locked' : 'active';
    const row = { ...session, key: `${session.hash}/${session.device}`, entry, note: noteOf(session.hash) ?? '', state };
    rows.push(row);
    if (state === 'active') byCode.set(session.hash, [...(byCode.get(session.hash) ?? []), row]);
  }
  for (const active of byCode.values()) {
    const limit = active[0].entry?.devices ?? null;
    if (limit === null || active.length <= limit) continue;
    active.sort((a, b) => a.first_ms - b.first_ms || a.device.localeCompare(b.device));
    for (const row of active.slice(limit)) row.state = 'over';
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
    rows.push({ hash, device, ip, country, city, ...event.detail, first_ms: null, last_ms: at_ms, signed_out_ms: null, lock: null, key, entry: codeOf(hash) ?? null, note: noteOf(hash) ?? '', state: 'refused' });
  }
  return rows.sort((a, b) => b.last_ms - a.last_ms);
}

/** The filters of the Sessions page as it opens: everything. */
export const ALL_SESSIONS = { text: '', code: '', system: '', country: '', state: '', days: 0 };

/** The sessions `filter` leaves: `text` in the code's note, the device, its place or address; its
 * code (`code`: a hash), system, country and state (`in`: signed in, over the limit or not); used in
 * the last `days` days (0: whenever). */
export function filterSessions(rows, filter, now) {
  const words = filter.text.trim().toLowerCase().split(/\s+/).filter(Boolean);
  return rows.filter((row) => {
    if (filter.code && row.hash !== filter.code) return false;
    if (filter.system && row.platform !== filter.system) return false;
    if (filter.country && row.country !== filter.country) return false;
    if (filter.state === 'in' ? !isIn(row.state) : filter.state && row.state !== filter.state) return false;
    if (filter.days && row.last_ms <= now - filter.days * DAY) return false;
    if (!words.length) return true;
    const text = [row.note, deviceName(row), row.os, systemName(row.platform), row.app, row.ip, placeName(row), row.device].join(' ').toLowerCase();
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

/** The codes of `list` as the Codes page shows them: working ones first, then the newest. */
export function codeRows(list, notes, summary, now) {
  return (list?.codes ?? [])
    .map((entry) => {
      const counts = summary.get(entry.hash);
      const active = counts?.active ?? 0;
      return {
        entry,
        hash: entry.hash,
        note: notes.get(entry.hash) ?? '',
        sealed: notes.get(entry.hash) === null,
        status: entryStatus(entry, now),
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

/** How long before its last day a code is said to expire soon. */
export const SOON = 14 * DAY;

/**
 * What the owner should look at, most pressing first: `[{kind, code?, …}]`, with the kinds `over` (a
 * code on more devices than it allows), `soon` (it expires within 14 days), `lockless` (codes a
 * limit can't hold for, together) and `off` (the switch is off, so nothing the owner changes reaches
 * the apps).
 */
export function attention(list, rows, now) {
  const found = [];
  if (list && !list.check_at_launch) found.push({ kind: 'off' });
  for (const row of rows) {
    if (row.status === 'active' && row.over) found.push({ kind: 'over', code: row });
  }
  for (const row of rows) {
    const left = row.entry.expires_ms == null ? Infinity : row.entry.expires_ms - now;
    if (row.status === 'active' && left <= SOON) found.push({ kind: 'soon', code: row, expires_ms: row.entry.expires_ms });
  }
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

/** What an event of the history says. */
export function eventText(event, formatExpiry) {
  const day = (ms) => (ms == null ? 'none' : formatExpiry(ms));
  const limit = (n) => (n == null ? 'no limit' : String(n));
  switch (event.kind) {
    case 'sign_in':
      return 'Signed in';
    case 'limit':
      return 'Refused: the code was at its device limit';
    case 'expired':
      return 'Refused: the code had expired';
    case 'left':
      return 'Signed out on the device (Remove Code)';
    case 'sign_out':
      return 'Signed out by you';
    case 'added':
      return 'Code added';
    case 'expiry':
      return `Expiry changed: ${day(event.detail?.from)} → ${day(event.detail?.to)}`;
    case 'limit_changed':
      return `Device limit changed: ${limit(event.detail?.from)} → ${limit(event.detail?.to)}`;
    case 'removed':
      return 'Code removed';
    case 'restored':
      return 'Code restored';
    case 'note':
      return 'Note changed';
    case 'locked':
      return 'Lock added to the code';
    default:
      return event.kind;
  }
}
