// What the owner's control panel asks (ADR-0043 §4, ADR-0054): the devices signed in with each
// code and with all of them, the history, how much the codes are used, signing devices out, the
// owner's changes for the history, and forgetting a deleted code. index.ts has checked who asks
// before anything here runs: the owner's signature, its time and nonce, and the page's origin.

import { isHex } from './protocol';
import { eventStatement } from './records';
import { DAY_MS, KEEP_DAILY_MS, utcDay } from './retention';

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
/** The operations about one code. */
const ABOUT_A_CODE = new Set(['devices', 'sign_out', 'log', 'forget']);

const DEVICE_FIELDS = 'device, state, platform, os, model, app, ip, country, city, first_ms, last_ms, signed_out_ms, lock';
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

/** How many devices each code has, and when it was last used. */
function counts(db: D1Database): D1PreparedStatement {
  return db.prepare(
    `SELECT hash, SUM(CASE WHEN state = 'active' THEN 1 ELSE 0 END) AS active,
       SUM(CASE WHEN state = 'signed_out' THEN 1 ELSE 0 END) AS signed_out, MAX(last_ms) AS last_ms
     FROM devices GROUP BY hash`,
  );
}

/** Everything the panel's first page shows, in one answer. */
async function overview(db: D1Database, now: number): Promise<AdminAnswer> {
  const [codes, used, platforms, versions, places, days, events] = await db.batch([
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
  ]);
  return {
    status: 200,
    body: {
      now_ms: now,
      codes: codes.results,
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

/** Signs one device out of a code (`device`), or all of them (`all`), or all but those that showed
 * the code whose lock is `lock` (after the owner locked a code that had none). */
async function signOut(db: D1Database, hash: string, payload: any, now: number): Promise<AdminAnswer> {
  const { device = null, all = false, lock = null } = payload;
  let which: string;
  let values: string[];
  if (all === true && device === null && lock === null) {
    which = '';
    values = [];
  } else if (all === true && device === null && isHex(lock, 32)) {
    which = 'AND lock IS NOT NULL AND lock != ?3';
    values = [lock];
  } else if (all === false && lock === null && isHex(device, 16)) {
    which = 'AND device = ?3';
    values = [device];
  } else {
    return refused('bad-request');
  }
  const [, done] = await db.batch([
    db
      .prepare(
        `INSERT INTO events (hash, at_ms, kind, device, detail)
         SELECT hash, ?2, 'sign_out', device, json_object('platform', platform, 'os', os, 'model', model, 'app', app)
         FROM devices WHERE hash = ?1 AND state = 'active' ${which}`,
      )
      .bind(hash, now, ...values),
    db.prepare(`UPDATE devices SET state = 'signed_out', signed_out_ms = ?2 WHERE hash = ?1 AND state = 'active' ${which}`).bind(hash, now, ...values),
  ]);
  const devices = done.meta.changes ?? 0;
  return { status: 200, body: device === null ? { signed_out: devices > 0, devices } : { signed_out: devices > 0 } };
}

async function log(db: D1Database, hash: string, payload: any, now: number): Promise<AdminAnswer> {
  const number = (v: unknown) => v === undefined || v === null || Number.isSafeInteger(v);
  if (!OWNER_EVENTS.has(payload.kind) || !number(payload.from) || !number(payload.to)) return refused('bad-request');
  await eventStatement(db, { hash, at: now, kind: payload.kind, detail: { from: payload.from ?? null, to: payload.to ?? null } }).run();
  return { status: 200, body: { ok: true } };
}

async function forget(db: D1Database, hash: string): Promise<AdminAnswer> {
  await db.batch(['devices', 'events', 'daily'].map((table) => db.prepare(`DELETE FROM ${table} WHERE hash = ?1`).bind(hash)));
  return { status: 200, body: { ok: true } };
}

/** Runs the operation `payload` asks for. */
export async function operate(db: D1Database, payload: any, now: number): Promise<AdminAnswer> {
  const { op, hash } = payload;
  if (ABOUT_A_CODE.has(op) && !isHex(hash, 32)) return refused('bad-request');
  switch (op) {
    case 'overview':
      return overview(db, now);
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
