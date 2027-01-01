// How long the Jellyfesh Pro server keeps what it records (ADR-0043 §2, legal/PRIVACY.md). Run
// once a day by the Worker's cron trigger:
//
// * a device signed in with a code: until 90 days after its last check, counting only time while
//   the controller's switch is on (while it is off, devices don't check, so nothing ages out; once
//   it is on again, they have 90 days to check in);
// * a device that was signed out: 90 days after the sign-out (after that it is unknown, which
//   signs it out all the same);
// * IP addresses and the country and city Cloudflare guesses from them: 30 days from when they
//   were seen, in device records and in the history;
// * the history, and how often each code was used on each day: 90 days;
// * admin request nonces: 10 minutes (only to refuse a request seen before);
// * wrong passwords and accounts made, with the address they came from: a day (ADR-0057 §4);
// * an account without Pro: a year after it was last used. One with Pro stays until the owner or the
//   person deletes it.
//
// Deleting a code in the control panel deletes its devices, its history and its counts at once (the
// `forget` admin operation), and so does deleting an account, there or in an app.

import { type Account, rightOf } from './accounts';
import { DAY_MS, utcDay } from './days';
import type { List } from './protocol';

export { DAY_MS, utcDay };
export const KEEP_DEVICES_MS = 90 * DAY_MS;
export const KEEP_SIGNED_OUT_MS = 90 * DAY_MS;
export const KEEP_ADDRESSES_MS = 30 * DAY_MS;
export const KEEP_EVENTS_MS = 90 * DAY_MS;
export const KEEP_DAILY_MS = 90 * DAY_MS;
export const KEEP_NONCES_MS = 10 * 60 * 1000;
export const KEEP_TRIES_MS = DAY_MS;
export const KEEP_UNUSED_ACCOUNTS_MS = 365 * DAY_MS;

/** Deletes what is past its time, at `now`. `list`: the owner's list, which says whether the code of
 * an account still works; without it, accounts with a code stay. */
export async function sweep(db: D1Database, now: number, list: List | null = null): Promise<void> {
  const switchOn = await db.prepare("SELECT value FROM meta WHERE key = 'switch_on_since_ms'").first<{ value: string }>();
  const onSince = switchOn ? Number(switchOn.value) : null;
  const statements = [
    db.prepare('DELETE FROM nonces WHERE at_ms < ?1').bind(now - KEEP_NONCES_MS),
    db.prepare('DELETE FROM tries WHERE at_ms < ?1').bind(now - KEEP_TRIES_MS),
    db.prepare('UPDATE devices SET ip = NULL, country = NULL, city = NULL WHERE ip IS NOT NULL AND last_ms < ?1').bind(now - KEEP_ADDRESSES_MS),
    db.prepare('UPDATE events SET ip = NULL, country = NULL, city = NULL WHERE ip IS NOT NULL AND at_ms < ?1').bind(now - KEEP_ADDRESSES_MS),
    db.prepare('DELETE FROM events WHERE at_ms < ?1').bind(now - KEEP_EVENTS_MS),
    db.prepare('DELETE FROM daily WHERE day <= ?1').bind(utcDay(now - KEEP_DAILY_MS)),
    db.prepare("DELETE FROM devices WHERE state = 'signed_out' AND signed_out_ms < ?1").bind(now - KEEP_SIGNED_OUT_MS),
  ];
  // Devices stop checking while the switch is off, so they age out only once it has been on for
  // the whole period.
  if (onSince !== null && Number.isFinite(onSince) && onSince <= now - KEEP_DEVICES_MS) {
    statements.push(db.prepare("DELETE FROM devices WHERE state = 'active' AND last_ms < ?1").bind(now - KEEP_DEVICES_MS));
  }
  await db.batch(statements);
  const { results } = await db
    .prepare('SELECT id, pro, pro_until_ms, devices, code FROM accounts WHERE COALESCE(last_ms, made_ms) < ?1')
    .bind(now - KEEP_UNUSED_ACCOUNTS_MS)
    .all<Account>();
  const unused = results.filter((account) => !rightOf(account, list, now).pro && (account.code === null || list)).map((account) => account.id);
  if (unused.length === 0) return;
  // However many they are, in one go: Cloudflare counts the queries of a run.
  const among = (table: string, column: string) => db.prepare(`DELETE FROM ${table} WHERE ${column} IN (SELECT value FROM json_each(?1))`).bind(JSON.stringify(unused));
  await db.batch([among('devices', 'hash'), among('events', 'hash'), among('daily', 'hash'), among('accounts', 'id')]);
}
