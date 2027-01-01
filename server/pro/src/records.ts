// What the Jellyfesh Pro server writes about the devices (ADR-0043 §2, ADR-0054, ADR-0057): signing
// in within a limit, what a device says at each check, signing out, the daily counts and the
// history. Codes are known only by their hash and accounts by their id; no code, no proof and no
// password is written.

import { utcDay } from './days';

/** A device as its app describes it, and the code (its hash) or the account (its id) it uses. */
export interface DeviceRequest {
  hash: string;
  device: string;
  platform: string;
  os: string;
  model: string;
  app: string;
}

/** Where a request came from. */
export interface Origin {
  ip: string;
  country: string | null;
  city: string | null;
}

/** What counts as one address where requests and tries are counted: an IPv4 address, and of an IPv6
 * one its network (/64), since a home or a phone has all the addresses in it. */
export function network(ip: string): string {
  if (!ip.includes(':')) return ip;
  const mapped = /^::ffff:(\d+\.\d+\.\d+\.\d+)$/i.exec(ip);
  if (mapped) return mapped[1];
  const [head, tail] = ip.split('%')[0].split('::');
  const first = head ? head.split(':') : [];
  const last = tail ? tail.split(':') : [];
  const groups = tail === undefined ? first : [...first, ...Array<string>(Math.max(0, 8 - first.length - last.length)).fill('0'), ...last];
  return `${groups.slice(0, 4).map((group) => group.toLowerCase().replace(/^0+(?=.)/, '')).join(':')}::/64`;
}

export interface EventFields {
  hash: string;
  at: number;
  kind: string;
  device?: string | null;
  detail?: object;
  ip?: string | null;
  country?: string | null;
  city?: string | null;
}

export function eventStatement(db: D1Database, event: EventFields): D1PreparedStatement {
  return db
    .prepare('INSERT INTO events (hash, at_ms, kind, device, detail, ip, country, city) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)')
    .bind(
      event.hash,
      event.at,
      event.kind,
      event.device ?? null,
      JSON.stringify(event.detail ?? {}),
      event.ip || null,
      event.country ?? null,
      event.city ?? null,
    );
}

/** Records an event unless the same happened within `every` ms: to the same device, or to the code
 * at all when anyone could have made up the device (`anyDevice`). */
export async function record(db: D1Database, event: EventFields, every: number, anyDevice = false): Promise<void> {
  const seen = await (anyDevice
    ? db.prepare('SELECT 1 FROM events WHERE hash = ?1 AND kind = ?2 AND at_ms > ?3 LIMIT 1').bind(event.hash, event.kind, event.at - every)
    : db
        .prepare('SELECT 1 FROM events WHERE hash = ?1 AND kind = ?2 AND at_ms > ?3 AND device = ?4 LIMIT 1')
        .bind(event.hash, event.kind, event.at - every, event.device ?? null)
  ).first();
  if (!seen) await eventStatement(db, event).run();
}

/** Who shares one device limit: the devices signed in with a code itself, those of an account, or
 * both once the code is joined to the account (ADR-0057 §3). */
export interface Places {
  /** The account's id. */
  account: string | null;
  /** The code's hash, and its lock when the list has one. */
  code: string | null;
  lock: string | null;
}

/** The devices that take one of the places (?1 the account, ?2 the code, ?3 its lock): signed in, and
 * once the code has a lock, not those that showed something else before it had one. */
const COUNTED = "hash IN (?1, ?2) AND state = 'active' AND (hash = ?1 OR lock IS NULL OR ?3 IS NULL OR lock = ?3)";

/** How many devices take a place. One that is signed in to the account and with its code takes one. */
export async function activeCount(db: D1Database, places: Places): Promise<number> {
  const row = await db
    .prepare(`SELECT COUNT(DISTINCT device) AS n FROM devices WHERE ${COUNTED}`)
    .bind(places.account, places.code, places.lock)
    .first<{ n: number }>();
  return row?.n ?? 0;
}

/** The devices that take a place, the last used first. */
export async function activeDevices(db: D1Database, places: Places): Promise<any[]> {
  const { results } = await db
    .prepare(`SELECT device, platform, os, model, app, first_ms, last_ms FROM devices WHERE ${COUNTED} ORDER BY last_ms DESC, device`)
    .bind(places.account, places.code, places.lock)
    .all<any>();
  const devices = new Map<string, any>();
  for (const row of results) {
    const same = devices.get(row.device);
    if (same) same.first_ms = Math.min(same.first_ms, row.first_ms);
    else devices.set(row.device, row);
  }
  return [...devices.values()];
}

/** One more use of a code or an account today; `first`: the device's first one today. */
export function useStatement(db: D1Database, input: DeviceRequest, now: number, first: boolean): D1PreparedStatement {
  return db
    .prepare(
      `INSERT INTO daily (hash, day, platform, uses, devices) VALUES (?1, ?2, ?3, 1, ?4)
       ON CONFLICT (hash, day, platform) DO UPDATE SET uses = daily.uses + 1, devices = daily.devices + excluded.devices`,
    )
    .bind(input.hash, utcDay(now), input.platform, first ? 1 : 0);
}

/** Signs this device in within `limit` (null: no limit), in one statement, so two devices signing
 * in at once can't both take the last place. A device that has a place keeps it, whatever the limit
 * is by now. `lock` is what stays of what the device showed: for an account the lock of its secret,
 * for a code only while the list has no lock for it. It changed a row if the device is signed in. */
export function signInStatement(
  db: D1Database,
  input: DeviceRequest,
  places: Places,
  limit: number | null,
  lock: string | null,
  origin: Origin,
  now: number,
): D1PreparedStatement {
  // An account that was blocked or deleted a moment ago signs nobody in.
  const open = input.hash === places.account ? 'AND EXISTS (SELECT 1 FROM accounts WHERE id = ?4 AND blocked = 0)' : '';
  return db
    .prepare(
      `INSERT INTO devices (hash, lock, device, state, platform, os, model, app, ip, country, city, first_ms, last_ms, signed_out_ms)
       SELECT ?4, ?5, ?6, 'active', ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?14, NULL
       WHERE (?15 IS NULL OR (SELECT COUNT(DISTINCT device) FROM devices WHERE ${COUNTED} AND device != ?6) < ?15
         OR EXISTS (SELECT 1 FROM devices WHERE ${COUNTED} AND device = ?6)) ${open}
       ON CONFLICT (hash, device) DO UPDATE SET lock = excluded.lock, state = 'active', platform = excluded.platform, os = excluded.os,
         model = excluded.model, app = excluded.app, ip = excluded.ip, country = excluded.country, city = excluded.city,
         last_ms = excluded.last_ms, signed_out_ms = NULL`,
    )
    .bind(
      places.account,
      places.code,
      places.lock,
      input.hash,
      lock,
      input.device,
      input.platform,
      input.os,
      input.model,
      input.app,
      origin.ip || null,
      origin.country,
      origin.city,
      now,
      limit,
    );
}

/** A device that is signed in used its code or account: what it says about itself now, and one more
 * use. `lock` as in signInStatement. */
export function touch(db: D1Database, input: DeviceRequest, lock: string | null, origin: Origin, now: number, first: boolean): D1PreparedStatement[] {
  return [
    db
      .prepare(
        `UPDATE devices SET platform = ?3, os = ?4, model = ?5, app = ?6, ip = ?7, country = ?8, city = ?9, last_ms = ?10, lock = ?11
         WHERE hash = ?1 AND device = ?2 AND state = 'active'`,
      )
      .bind(input.hash, input.device, input.platform, input.os, input.model, input.app, origin.ip || null, origin.country, origin.city, now, lock),
    useStatement(db, input, now, first),
  ];
}

/** Signs devices out of `hashes` (a code, an account, or an account and its code), each with an event
 * that says what it was: all of them, or those `which` is about (`values`, from ?4 on). `by`: who did
 * it, when it wasn't the owner. The last statement's changes are how many. */
export function signOutStatements(
  db: D1Database,
  hashes: [string, string | null],
  now: number,
  which = '',
  values: string[] = [],
  by: 'person' | null = null,
): [D1PreparedStatement, D1PreparedStatement] {
  const signedIn = `hash IN (?1, ?2) AND state = 'active' ${which}`;
  const detail = `'platform', platform, 'os', os, 'model', model, 'app', app${by ? `, 'by', '${by}'` : ''}`;
  return [
    db
      .prepare(`INSERT INTO events (hash, at_ms, kind, device, detail) SELECT hash, ?3, 'sign_out', device, json_object(${detail}) FROM devices WHERE ${signedIn}`)
      .bind(...hashes, now, ...values),
    db.prepare(`UPDATE devices SET state = 'signed_out', signed_out_ms = ?3 WHERE ${signedIn}`).bind(...hashes, now, ...values),
  ];
}

/** Deletes everything recorded under a code's hash or an account's id. */
export function forgetStatements(db: D1Database, hash: string): D1PreparedStatement[] {
  return ['devices', 'events', 'daily'].map((table) => db.prepare(`DELETE FROM ${table} WHERE hash = ?1`).bind(hash));
}
