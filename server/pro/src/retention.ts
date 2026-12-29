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
// * admin request nonces: 10 minutes (only to refuse a request seen before).
//
// Deleting a code in the control panel deletes its devices, its history and its counts at once (the
// `forget` admin operation).

export const DAY_MS = 86_400_000;
export const KEEP_DEVICES_MS = 90 * DAY_MS;
export const KEEP_SIGNED_OUT_MS = 90 * DAY_MS;
export const KEEP_ADDRESSES_MS = 30 * DAY_MS;
export const KEEP_EVENTS_MS = 90 * DAY_MS;
export const KEEP_DAILY_MS = 90 * DAY_MS;
export const KEEP_NONCES_MS = 10 * 60 * 1000;

/** The day in UTC, YYYY-MM-DD: the days uses are counted by. */
export function utcDay(ms: number): string {
  return new Date(ms).toISOString().slice(0, 10);
}

/** Deletes what is past its time, at `now`. */
export async function sweep(db: D1Database, now: number): Promise<void> {
  const switchOn = await db.prepare("SELECT value FROM meta WHERE key = 'switch_on_since_ms'").first<{ value: string }>();
  const onSince = switchOn ? Number(switchOn.value) : null;
  const statements = [
    db.prepare('DELETE FROM nonces WHERE at_ms < ?1').bind(now - KEEP_NONCES_MS),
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
}
