// What the owner's control panel asks (ADR-0043 §4, ADR-0054, ADR-0057 §5): the devices signed in
// with each code or account and with all of them, the history, how much they are used, signing
// devices out, the owner's changes for the history, forgetting a deleted code, and the accounts:
// making one, what it may do, a new password, deleting it, and who may make one. index.ts has
// checked who asks before anything here runs: the owner's signature, its time and nonce, and the
// page's origin.

import { type Account, deleteAccount, DEVICES, rightOf, SIGN_UP, signUp } from './accounts';
import { foldName, isHex, type List, MAX_DEVICES, readName, tryName, verifierOf } from './protocol';
import { eventStatement, forgetStatements, signOutStatements } from './records';
import { DAY_MS, utcDay } from './days';
import { KEEP_DAILY_MS } from './retention';

/** What a list of devices, a page of sessions and a page of the history hold at most. */
export const MAX_ROWS = 500;
/** How far back devices that were refused at a code's limit are listed: as long as their address
 * is kept. */
const REFUSED_MS = 30 * DAY_MS;
/** The most of them. */
const MAX_REFUSED = 200;
/** The days and the events the overview holds. */
const OVERVIEW_DAYS = 30;
const OVERVIEW_EVENTS = 12;

/** The owner's events: what the panel may put into the history. */
const OWNER_EVENTS = new Set(['added', 'expiry', 'limit_changed', 'removed', 'restored', 'note', 'locked']);
/** The operations about one code or account (`hash`), and about one account (`id`). */
const ABOUT_ONE = new Set(['devices', 'sign_out', 'log', 'forget']);
const ABOUT_AN_ACCOUNT = new Set(['account_add', 'account_set', 'account_password', 'account_forget']);
/** How long an account that a person made counts as new. */
const NEW_MS = 7 * DAY_MS;
/** The longest note, sealed. */
const MAX_NOTE = 4096;

/** What a hash is a code's. An account's device has the lock of its secret, which says nothing to
 * the panel: there a lock is what a device showed for a code without one. */
const NOT_AN_ACCOUNT = 'hash NOT IN (SELECT id FROM accounts)';
const DEVICE_FIELDS = `device, state, platform, os, model, app, ip, country, city, first_ms, last_ms, signed_out_ms,
  CASE WHEN ${NOT_AN_ACCOUNT} THEN lock END AS lock`;
const EVENT_FIELDS = 'id, hash, at_ms, kind, device, detail, ip, country, city';

export interface AdminAnswer {
  status: number;
  body: Record<string, unknown>;
}

const refused = (error: string): AdminAnswer => ({ status: 400, body: { error } });

/** An event as the panel gets it: its detail read. */
function event(row: any): any {
  let detail = {};
  try {
    detail = JSON.parse(row.detail);
  } catch {
    // Written by this server: always JSON.
  }
  return { ...row, detail };
}

/** The first of the last `days` days, today included. */
function firstDay(now: number, days: number): string {
  return utcDay(now - (days - 1) * DAY_MS);
}

/** Devices a code's limit kept out in the last 30 days and that are not signed in with it now, each
 * with what it said when it last tried (all codes, or `hash`). */
function refusals(db: D1Database, now: number, hash: string | null): D1PreparedStatement {
  return db
    .prepare(
      `SELECT hash, device, MAX(at_ms) AS at_ms, detail, ip, country, city FROM events
       WHERE kind = 'limit' AND at_ms > ?1 AND device IS NOT NULL ${hash ? 'AND hash = ?2' : ''}
         AND NOT EXISTS (SELECT 1 FROM devices WHERE devices.hash = events.hash AND devices.device = events.device AND devices.state = 'active')
       GROUP BY hash, device ORDER BY at_ms DESC LIMIT ${MAX_REFUSED}`,
    )
    .bind(...(hash ? [now - REFUSED_MS, hash] : [now - REFUSED_MS]));
}

/** How many devices each code or account has, and when it was last used. */
const COUNTS = `SELECT hash, SUM(CASE WHEN state = 'active' THEN 1 ELSE 0 END) AS active,
  SUM(CASE WHEN state = 'signed_out' THEN 1 ELSE 0 END) AS signed_out, MAX(last_ms) AS last_ms FROM devices`;

/** That of every code. */
function counts(db: D1Database): D1PreparedStatement {
  return db.prepare(`${COUNTS} WHERE ${NOT_AN_ACCOUNT} GROUP BY hash`);
}

/** How many accounts there are, have Pro now, wait for it (they have neither Pro nor a code) and are
 * blocked, and how many people made in the last days. */
function countAccounts(accounts: Account[], list: List | null, now: number) {
  const open = accounts.filter((account) => !account.blocked);
  const pro = open.filter((account) => rightOf(account, list, now).pro);
  return {
    total: accounts.length,
    pro: pro.length,
    waiting: open.filter((account) => account.code === null && !pro.includes(account)).length,
    blocked: accounts.length - open.length,
    new: accounts.filter((account) => account.made_by === 'person' && account.made_ms > now - NEW_MS).length,
  };
}

/** Everything the panel's first page shows, in one answer. */
async function overview(db: D1Database, now: number, list: List | null): Promise<AdminAnswer> {
  const [codes, used, platforms, versions, places, days, events, accounts] = await db.batch<any>([
    counts(db),
    db
      .prepare(
        `SELECT COUNT(*) AS active, COALESCE(SUM(last_ms > ?1), 0) AS day, COALESCE(SUM(last_ms > ?2), 0) AS week,
           COALESCE(SUM(last_ms > ?3), 0) AS month FROM devices WHERE state = 'active'`,
      )
      .bind(now - DAY_MS, now - 7 * DAY_MS, now - 30 * DAY_MS),
    db.prepare("SELECT platform, COUNT(*) AS active FROM devices WHERE state = 'active' GROUP BY platform ORDER BY active DESC, platform"),
    db.prepare("SELECT app, COUNT(*) AS active FROM devices WHERE state = 'active' GROUP BY app ORDER BY active DESC, app DESC LIMIT 50"),
    db.prepare(
      `SELECT country, city, COUNT(*) AS active FROM devices WHERE state = 'active' AND country IS NOT NULL
       GROUP BY country, city ORDER BY active DESC, country, city LIMIT 100`,
    ),
    db
      .prepare('SELECT day, platform, SUM(uses) AS uses, SUM(devices) AS devices FROM daily WHERE day >= ?1 GROUP BY day, platform ORDER BY day, platform')
      .bind(firstDay(now, OVERVIEW_DAYS)),
    db.prepare(`SELECT ${EVENT_FIELDS} FROM events ORDER BY id DESC LIMIT ${OVERVIEW_EVENTS}`),
    db.prepare('SELECT id, pro, pro_until_ms, devices, code, blocked, made_by, made_ms FROM accounts'),
  ]);
  return {
    status: 200,
    body: {
      now_ms: now,
      codes: codes.results,
      accounts: countAccounts(accounts.results, list, now),
      used: used.results[0],
      platforms: platforms.results,
      versions: versions.results,
      places: places.results,
      days: days.results,
      events: events.results.map(event),
    },
  };
}

/** Where the next page of the sessions starts: after the row with these three. */
interface Cursor {
  last_ms: number;
  hash: string;
  device: string;
}

function cursor(value: any): Cursor | null | undefined {
  if (value === undefined || value === null) return null;
  if (!Number.isSafeInteger(value?.last_ms) || !isHex(value.hash, 32) || !isHex(value.device, 16)) return undefined;
  return { last_ms: value.last_ms, hash: value.hash, device: value.device };
}

/** The devices signed in or out with every code, the last used first, a page at a time. */
async function sessions(db: D1Database, payload: any, now: number): Promise<AdminAnswer> {
  const before = cursor(payload.before);
  if (before === undefined) return refused('bad-request');
  const page = db
    .prepare(
      `SELECT hash, ${DEVICE_FIELDS} FROM devices ${before ? 'WHERE (last_ms, hash, device) < (?1, ?2, ?3)' : ''}
       ORDER BY last_ms DESC, hash DESC, device DESC LIMIT ${MAX_ROWS + 1}`,
    )
    .bind(...(before ? [before.last_ms, before.hash, before.device] : []));
  const [rows, kept] = await db.batch<any>(before ? [page] : [page, refusals(db, now, null)]);
  const shown = rows.results.slice(0, MAX_ROWS);
  const last = shown.at(-1);
  return {
    status: 200,
    body: {
      now_ms: now,
      sessions: shown,
      next: rows.results.length > MAX_ROWS ? { last_ms: last.last_ms, hash: last.hash, device: last.device } : null,
      refused: (kept?.results ?? []).map(event),
    },
  };
}

async function devices(db: D1Database, hash: string, now: number): Promise<AdminAnswer> {
  const [rows, kept] = await db.batch<any>([
    db.prepare(`SELECT ${DEVICE_FIELDS} FROM devices WHERE hash = ?1 ORDER BY state, last_ms DESC LIMIT ${MAX_ROWS}`).bind(hash),
    refusals(db, now, hash),
  ]);
  return { status: 200, body: { now_ms: now, devices: rows.results, refused: kept.results.map(event) } };
}

/** The history, newest first: a code's (`hash`) or every code's, a page at a time (`before`: the
 * last event's id of the page before). */
async function history(db: D1Database, payload: any, now: number): Promise<AdminAnswer> {
  const { hash = null, before = null } = payload;
  if (hash !== null && !isHex(hash, 32)) return refused('bad-request');
  if (before !== null && !Number.isSafeInteger(before)) return refused('bad-request');
  const from = before ?? Number.MAX_SAFE_INTEGER;
  const { results } = await db
    .prepare(`SELECT ${EVENT_FIELDS} FROM events WHERE id < ?1 ${hash ? 'AND hash = ?2' : ''} ORDER BY id DESC LIMIT ${MAX_ROWS + 1}`)
    .bind(...(hash ? [from, hash] : [from]))
    .all<any>();
  const shown = results.slice(0, MAX_ROWS);
  return { status: 200, body: { now_ms: now, events: shown.map(event), next: results.length > MAX_ROWS ? shown.at(-1).id : null } };
}

/** The uses of a code (`hash`) or of all of them on each of the last `days` days, by system. A day
 * without a use has no row. */
async function activity(db: D1Database, payload: any, now: number): Promise<AdminAnswer> {
  const { hash = null, days = OVERVIEW_DAYS } = payload;
  if (hash !== null && !isHex(hash, 32)) return refused('bad-request');
  if (!Number.isInteger(days) || days < 1 || days > KEEP_DAILY_MS / DAY_MS) return refused('bad-request');
  const from = firstDay(now, days);
  const { results } = await (hash
    ? db.prepare('SELECT day, platform, uses, devices FROM daily WHERE hash = ?1 AND day >= ?2 ORDER BY day, platform').bind(hash, from)
    : db
        .prepare('SELECT day, platform, SUM(uses) AS uses, SUM(devices) AS devices FROM daily WHERE day >= ?1 GROUP BY day, platform ORDER BY day, platform')
        .bind(from)
  ).all();
  return { status: 200, body: { now_ms: now, days: results } };
}

/** Signs one device out of a code or an account (`device`), or all of them (`all`), or of a code all
 * but those that showed the one whose lock is `lock` (after the owner locked a code that had none). */
async function signOut(db: D1Database, hash: string, payload: any, now: number): Promise<AdminAnswer> {
  const { device = null, all = false, lock = null } = payload;
  let which: string;
  let values: string[];
  if (all === true && device === null && lock === null) {
    which = '';
    values = [];
  } else if (all === true && device === null && isHex(lock, 32)) {
    which = `AND lock IS NOT NULL AND lock != ?4 AND ${NOT_AN_ACCOUNT}`;
    values = [lock];
  } else if (all === false && lock === null && isHex(device, 16)) {
    which = 'AND device = ?4';
    values = [device];
  } else {
    return refused('bad-request');
  }
  const [, done] = await db.batch(signOutStatements(db, [hash, null], now, which, values));
  const devices = done.meta.changes ?? 0;
  return { status: 200, body: device === null ? { signed_out: devices > 0, devices } : { signed_out: devices > 0 } };
}

async function log(db: D1Database, hash: string, payload: any, now: number): Promise<AdminAnswer> {
  const number = (v: unknown) => v === undefined || v === null || Number.isSafeInteger(v);
  if (!OWNER_EVENTS.has(payload.kind) || !number(payload.from) || !number(payload.to)) return refused('bad-request');
  await eventStatement(db, { hash, at: now, kind: payload.kind, detail: { from: payload.from ?? null, to: payload.to ?? null } }).run();
  return { status: 200, body: { ok: true } };
}

/** Forgets a code the owner deleted. An account it was joined to has none from now on. */
async function forget(db: D1Database, hash: string): Promise<AdminAnswer> {
  await db.batch([...forgetStatements(db, hash), db.prepare('UPDATE accounts SET code = NULL WHERE code = ?1').bind(hash)]);
  return { status: 200, body: { ok: true } };
}

// ---- accounts -----------------------------------------------------------------------------------

const done = (fields: object = {}): AdminAnswer => ({ status: 200, body: { ok: true, ...fields } });

/** Every account with what the owner gave it, its devices and when it was last used, the newest
 * first. */
async function accounts(db: D1Database, now: number): Promise<AdminAnswer> {
  const { results } = await db
    .prepare(
      `SELECT id, name, made_by, pro, pro_until_ms, devices, code, temporary, blocked, note, made_ms,
         MAX(COALESCE(accounts.last_ms, 0), COALESCE(used.last_ms, 0)) AS last_ms, COALESCE(active, 0) AS active, COALESCE(signed_out, 0) AS signed_out
       FROM accounts LEFT JOIN (${COUNTS} GROUP BY hash) AS used ON used.hash = accounts.id ORDER BY made_ms DESC, id`,
    )
    .all<any>();
  const shown = results.map((row) => ({ ...row, pro: row.pro === 1, temporary: row.temporary === 1, blocked: row.blocked === 1, last_ms: row.last_ms || null }));
  return { status: 200, body: { now_ms: now, sign_up: await signUp(db), accounts: shown } };
}

/** What the owner gives an account. */
interface Given {
  pro: boolean;
  pro_until_ms: number | null;
  devices: number | null;
  note: string | null;
}

/** What `payload` gives an account that has `before`, or null when that can't be. */
function given(payload: any, before: Given): Given | null {
  const { pro = before.pro, devices = before.devices, note = before.note } = payload;
  // An end goes with the Pro that it ends.
  const until = payload.pro_until_ms === undefined ? (pro ? before.pro_until_ms : null) : payload.pro_until_ms;
  if (typeof pro !== 'boolean' || (until !== null && (!pro || !Number.isSafeInteger(until) || until <= 0))) return null;
  if (devices !== null && (!Number.isInteger(devices) || devices < 1 || devices > MAX_DEVICES)) return null;
  if (note !== null && (typeof note !== 'string' || note.length > MAX_NOTE)) return null;
  return { pro, pro_until_ms: until, devices, note: note || null };
}

/** Makes an account, whose password the panel made: the person should choose another. */
async function addAccount(db: D1Database, payload: any, now: number): Promise<AdminAnswer> {
  const { id, key } = payload;
  const gives = given(payload, { pro: false, pro_until_ms: null, devices: DEVICES, note: null });
  if (!isHex(key, 32) || typeof payload.name !== 'string' || !gives) return refused('bad-request');
  const name = readName(payload.name);
  if (name === null) return refused('name');
  const verifier = await verifierOf(id, key);
  const made = await db
    .prepare(
      `INSERT INTO accounts (id, name, folded, verifier, made_by, pro, pro_until_ms, devices, temporary, note, made_ms)
       VALUES (?1, ?2, ?3, ?4, 'owner', ?5, ?6, ?7, 1, ?8, ?9) ON CONFLICT DO NOTHING`,
    )
    .bind(id, name, foldName(name), verifier, gives.pro ? 1 : 0, gives.pro_until_ms, gives.devices, gives.note, now)
    .run();
  if ((made.meta.changes ?? 0) === 0) {
    // The same request again, after an answer that got lost: the account is there.
    const there = await db.prepare('SELECT 1 FROM accounts WHERE id = ?1 AND folded = ?2 AND verifier = ?3').bind(id, foldName(name), verifier).first();
    return there ? done() : { status: 409, body: { error: 'taken' } };
  }
  await db.batch([
    eventStatement(db, { hash: id, at: now, kind: 'account_added', detail: { name } }),
    ...(gives.pro ? [eventStatement(db, { hash: id, at: now, kind: 'pro_on', detail: { to: gives.pro_until_ms } })] : []),
  ]);
  return done();
}

/** Changes what an account may do: its Pro and until when, its device limit, its note, and whether
 * it may sign in. Blocking signs its devices out. */
async function setAccount(db: D1Database, account: Account, payload: any, now: number): Promise<AdminAnswer> {
  const before = { pro: account.pro === 1, pro_until_ms: account.pro_until_ms, devices: account.devices, note: account.note };
  const after = given(payload, before);
  const blocked = payload.blocked ?? account.blocked === 1;
  const changes = ['pro', 'pro_until_ms', 'devices', 'note', 'blocked'].some((field) => payload[field] !== undefined);
  if (!after || typeof blocked !== 'boolean' || !changes) return refused('bad-request');
  const event = (kind: string, detail: object = {}) => eventStatement(db, { hash: account.id, at: now, kind, detail });
  const events: D1PreparedStatement[] = [];
  if (after.pro && !before.pro) events.push(event('pro_on', { to: after.pro_until_ms }));
  if (!after.pro && before.pro) events.push(event('pro_off'));
  if (after.pro && before.pro && after.pro_until_ms !== before.pro_until_ms) events.push(event('expiry', { from: before.pro_until_ms, to: after.pro_until_ms }));
  if (after.devices !== before.devices) events.push(event('limit_changed', { from: before.devices, to: after.devices }));
  if (after.note !== before.note) events.push(event('note', { from: null, to: null }));
  if (blocked !== (account.blocked === 1)) events.push(event(blocked ? 'blocked' : 'unblocked'));
  const results = await db.batch([
    db
      .prepare('UPDATE accounts SET pro = ?2, pro_until_ms = ?3, devices = ?4, note = ?5, blocked = ?6 WHERE id = ?1')
      .bind(account.id, after.pro ? 1 : 0, after.pro_until_ms, after.devices, after.note, blocked ? 1 : 0),
    ...events,
    ...(blocked ? signOutStatements(db, [account.id, null], now) : []),
  ]);
  return done(payload.blocked === true ? { devices: results.at(-1)!.meta.changes ?? 0 } : {});
}

/** A new password for an account, which the panel made: the person should choose another. Wrong
 * tries so far don't keep them waiting. */
async function setPassword(db: D1Database, account: Account, payload: any, now: number): Promise<AdminAnswer> {
  const { key, sign_out = false } = payload;
  if (!isHex(key, 32) || typeof sign_out !== 'boolean') return refused('bad-request');
  const results = await db.batch([
    db.prepare('UPDATE accounts SET verifier = ?2, temporary = 1 WHERE id = ?1').bind(account.id, await verifierOf(account.id, key)),
    db.prepare("DELETE FROM tries WHERE name = ?1 AND kind = 'password'").bind(await tryName(account.folded)),
    eventStatement(db, { hash: account.id, at: now, kind: 'password', detail: { by: 'owner' } }),
    ...(sign_out ? signOutStatements(db, [account.id, null], now) : []),
  ]);
  return done(sign_out ? { devices: results.at(-1)!.meta.changes ?? 0 } : {});
}

async function setSignUp(db: D1Database, value: any): Promise<AdminAnswer> {
  if (!SIGN_UP.includes(value)) return refused('bad-request');
  await db.prepare("INSERT INTO meta (key, value) VALUES ('sign_up', ?1) ON CONFLICT (key) DO UPDATE SET value = excluded.value").bind(value).run();
  return done();
}

/** Runs an operation about one account. */
async function operateAccount(db: D1Database, op: string, payload: any, now: number): Promise<AdminAnswer> {
  if (!isHex(payload.id, 32)) return refused('bad-request');
  if (op === 'account_add') return addAccount(db, payload, now);
  const account = await db.prepare('SELECT * FROM accounts WHERE id = ?1').bind(payload.id).first<Account>();
  if (!account) return { status: 404, body: { error: 'unknown-account' } };
  if (op === 'account_set') return setAccount(db, account, payload, now);
  if (op === 'account_password') return setPassword(db, account, payload, now);
  await deleteAccount(db, account);
  return done();
}

/** Runs the operation `payload` asks for. `list`: the owner's list, for what it says of the codes that
 * accounts have. */
export async function operate(db: D1Database, payload: any, now: number, list: () => Promise<List | null>): Promise<AdminAnswer> {
  const { op, hash } = payload;
  if (ABOUT_ONE.has(op) && !isHex(hash, 32)) return refused('bad-request');
  if (ABOUT_AN_ACCOUNT.has(op)) return operateAccount(db, op, payload, now);
  switch (op) {
    case 'overview':
      return overview(db, now, await list());
    case 'accounts':
      return accounts(db, now);
    case 'sign_up':
      return setSignUp(db, payload.value);
    case 'summary':
      return { status: 200, body: { now_ms: now, codes: (await counts(db).all()).results } };
    case 'sessions':
      return sessions(db, payload, now);
    case 'devices':
      return devices(db, hash, now);
    case 'history':
      return history(db, payload, now);
    case 'activity':
      return activity(db, payload, now);
    case 'sign_out':
      return signOut(db, hash, payload, now);
    case 'log':
      return log(db, hash, payload, now);
    case 'forget':
      return forget(db, hash);
    default:
      return refused('unknown-op');
  }
}
