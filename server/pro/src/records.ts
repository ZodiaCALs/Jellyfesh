// What the Jellyfesh Pro server writes about the devices (ADR-0043 §2, ADR-0054): signing in within
// a code's limit, what a device says at each check, the daily counts and the history. Codes are
// known only by their hash; no code and no proof is written.

import { utcDay } from './retention';

/** A device as its app describes it, and the code it uses. */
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

/** The active devices that count for a code: all, but once the code has a lock (`lock`), not those
 * that showed something else before it had one. */
const COUNTED = "state = 'active' AND (lock IS NULL OR ?2 IS NULL OR lock = ?2)";

/** How many devices are signed in with the code whose lock is `lock` (null: it has none). */
export async function activeCount(db: D1Database, hash: string, lock: string | null): Promise<number> {
  const row = await db.prepare(`SELECT COUNT(*) AS n FROM devices WHERE hash = ?1 AND ${COUNTED}`).bind(hash, lock).first<{ n: number }>();
  return row?.n ?? 0;
}

/** One more use of a code today; `first`: the device's first one today. */
export function useStatement(db: D1Database, input: DeviceRequest, now: number, first: boolean): D1PreparedStatement {
  return db
    .prepare(
      `INSERT INTO daily (hash, day, platform, uses, devices) VALUES (?1, ?2, ?3, 1, ?4)
       ON CONFLICT (hash, day, platform) DO UPDATE SET uses = daily.uses + 1, devices = daily.devices + excluded.devices`,
    )
    .bind(input.hash, utcDay(now), input.platform, first ? 1 : 0);
}

/** Signs this device in within `limit` (null: no limit), in one statement, so two devices signing
 * in at once can't both take the last place. `lock` is the code's own; `shown` the lock of what the
 * device showed, kept only while the code has none. Returns whether it is signed in. */
export async function signIn(
  db: D1Database,
  input: DeviceRequest,
  limit: number | null,
  { lock, shown }: { lock: string | null; shown: string | null },
  origin: Origin,
  now: number,
): Promise<boolean> {
  const result = await db
    .prepare(
      `INSERT INTO devices (hash, lock, device, state, platform, os, model, app, ip, country, city, first_ms, last_ms, signed_out_ms)
       SELECT ?1, ?3, ?4, 'active', ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?12, NULL
       WHERE ?13 IS NULL OR (SELECT COUNT(*) FROM devices WHERE hash = ?1 AND ${COUNTED} AND device != ?4) < ?13
       ON CONFLICT (hash, device) DO UPDATE SET lock = excluded.lock, state = 'active', platform = excluded.platform, os = excluded.os,
         model = excluded.model, app = excluded.app, ip = excluded.ip, country = excluded.country, city = excluded.city,
         last_ms = excluded.last_ms, signed_out_ms = NULL`,
    )
    .bind(input.hash, lock, shown, input.device, input.platform, input.os, input.model, input.app, origin.ip || null, origin.country, origin.city, now, limit)
    .run();
  return (result.meta.changes ?? 0) > 0;
}

/** A device that is signed in used its code: what it says about itself now, and one more use. */
export function touch(db: D1Database, input: DeviceRequest, shown: string | null, origin: Origin, now: number, first: boolean): D1PreparedStatement[] {
  return [
    db
      .prepare(
        `UPDATE devices SET platform = ?3, os = ?4, model = ?5, app = ?6, ip = ?7, country = ?8, city = ?9, last_ms = ?10, lock = ?11
         WHERE hash = ?1 AND device = ?2 AND state = 'active'`,
      )
      .bind(input.hash, input.device, input.platform, input.os, input.model, input.app, origin.ip || null, origin.country, origin.city, now, shown),
    useStatement(db, input, now, first),
  ];
}
